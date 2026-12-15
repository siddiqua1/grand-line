//! The interactive demo owns a separate workspace. No command starts a harness.
use super::{Claim, Decision, Result, Settings, balances, policy};
use rusqlite::{Transaction, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

const SCENARIO: &str = "walkthrough";
const PROJECTS: [&str; 3] = ["Atlas", "Relay", "Prism"];

pub struct Walkthrough(rusqlite::Connection);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    project: String,
    revision: i64,
    command: Command,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Command {
    Choose(u8),
    Pause,
    Resume,
    Reopen,
}

impl Walkthrough {
    pub fn open(path: &Path) -> Result<Self> {
        let mut settings = Settings::open(path)?;
        let tx = settings
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS demo_project(
               project TEXT PRIMARY KEY, revision INTEGER NOT NULL DEFAULT 1,
               paused INTEGER NOT NULL DEFAULT 0, choice INTEGER CHECK(choice IN (0,1))
             );
             CREATE TABLE IF NOT EXISTS demo_activity(
               id INTEGER PRIMARY KEY, project TEXT NOT NULL, revision INTEGER NOT NULL,
               event TEXT NOT NULL, choice INTEGER, observed_at INTEGER NOT NULL DEFAULT(unixepoch()),
               UNIQUE(project,revision)
             );"
        )?;
        if !tx.query_row("SELECT EXISTS(SELECT 1 FROM demo_project)", [], |r| {
            r.get::<_, bool>(0)
        })? {
            let config = super::super::validate(include_bytes!("../../../grand-line.toml"))?;
            if tx.execute(
                "UPDATE settings SET active=?1, revision=1 WHERE id=1 AND revision=0",
                [config],
            )? != 1
            {
                return Err("Use a dedicated walkthrough database".into());
            }
            let (revision, config) = policy(&tx)?;
            let mut capacity = balances(&tx, SCENARIO, &config)?;
            for (project, points) in PROJECTS.into_iter().zip([45, 40, 15]) {
                let claim = Claim {
                    project,
                    unit: "prototype",
                    role: "implementation",
                    points,
                };
                if !matches!(
                    claim.apply(&tx, SCENARIO, &config, revision, &mut capacity, None)?,
                    Decision::Claimed { .. }
                ) {
                    return Err("Unable to allocate fixture work".into());
                }
                tx.execute("INSERT INTO demo_project(project) VALUES(?1)", [project])?;
                tx.execute(
                    "INSERT INTO demo_activity(project,revision,event) VALUES(?1,1,'prototype')",
                    [project],
                )?;
            }
        }
        tx.commit()?;
        Ok(Self(settings.0))
    }

    pub fn snapshot(&mut self) -> Result<Value> {
        let tx = self.0.transaction()?;
        let result = snapshot(&tx)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn act(&mut self, action: Action) -> Result<Value> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Action {
            project,
            revision,
            command,
        } = action;
        let (paused, choice): (bool, Option<u8>) = tx.query_row(
            "SELECT paused,choice FROM demo_project WHERE project=?1 AND revision=?2",
            params![project, revision],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (event, next_paused, next_choice) = match command {
            Command::Choose(index @ 0..=1) if !paused && choice.is_none() => {
                ("chosen", false, Some(index))
            }
            Command::Reopen if !paused && choice.is_some() => ("reopened", false, None),
            Command::Pause if !paused => ("paused", true, choice),
            Command::Resume if paused => ("resumed", false, choice),
            _ => return Err("Action unavailable at this revision".into()),
        };
        tx.execute(
            "UPDATE demo_project SET revision=revision+1,paused=?2,choice=?3 WHERE project=?1",
            params![project, next_paused, next_choice],
        )?;
        tx.execute(
            "INSERT INTO demo_activity(project,revision,event,choice) VALUES(?1,?2,?3,?4)",
            params![project, revision + 1, event, next_choice],
        )?;
        let result = snapshot(&tx)?;
        tx.commit()?;
        Ok(result)
    }
}

fn snapshot(tx: &Transaction<'_>) -> Result<Value> {
    let capacity = Settings::report(tx, SCENARIO, None)?;
    let projects = tx
        .prepare_cached("SELECT project,revision,paused,choice FROM demo_project ORDER BY rowid")?
        .query_map([], |row| {
            Ok(json!({
                "name":row.get::<_,String>(0)?,"revision":row.get::<_,i64>(1)?,
                "paused":row.get::<_,bool>(2)?,"choice":row.get::<_,Option<u8>>(3)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let activity = tx.prepare_cached("SELECT id,project,revision,event,choice,observed_at FROM demo_activity ORDER BY id DESC LIMIT 32")?
        .query_map([],|row|Ok(json!({
            "id":row.get::<_,i64>(0)?,"project":row.get::<_,String>(1)?,
            "revision":row.get::<_,i64>(2)?,"event":row.get::<_,String>(3)?,
            "choice":row.get::<_,Option<u8>>(4)?,"observed_at":row.get::<_,i64>(5)?
        })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"projects":projects,"activity":activity,"capacity":capacity}))
}
