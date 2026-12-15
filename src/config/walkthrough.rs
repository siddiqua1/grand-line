//! The interactive demo owns a separate workspace. No command starts a harness.
use super::{Claim, Settings, simulation::Result};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

mod checks;

const SCENARIO: &str = "walkthrough";
const PROJECTS: [&str; 3] = ["Atlas", "Relay", "Prism"];

#[derive(PartialEq, Eq)]
pub enum History {
    All,
    Decisions,
}

pub struct Walkthrough {
    db: rusqlite::Connection,
    catch_up: bool,
    instance: String,
}

#[derive(Debug)]
pub struct ActionConflict;

impl std::fmt::Display for ActionConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Action unavailable for this workspace, project or policy revision")
    }
}

impl std::error::Error for ActionConflict {}

#[derive(Deserialize)]
pub struct Action(Change);

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Change {
    Project {
        workspace: String,
        project: String,
        revision: i64,
        command: Command,
    },
    Reserve {
        workspace: String,
        provider: super::Provider,
        policy: i64,
        reserve: u8,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Command {
    Choose(u8),
    Pause,
    Resume,
    Reopen,
    Seen,
    StartView(StartView),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartView {
    version: i64,
    layout: Layout,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Layout {
    Board,
    Graph,
}

impl Walkthrough {
    pub fn open(path: &Path) -> Result<Self> {
        Self::initialize(path, false)
    }

    pub fn open_catch_up(path: &Path) -> Result<Self> {
        Self::initialize(path, true)
    }

    fn initialize(path: &Path, catch_up: bool) -> Result<Self> {
        let mut settings = Settings::open(path)?;
        let tx = settings
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS demo_workspace(
               id INTEGER PRIMARY KEY CHECK(id=1), identity TEXT NOT NULL
             );
             INSERT OR IGNORE INTO demo_workspace(id,identity) VALUES(1,hex(randomblob(16)));
             CREATE TABLE IF NOT EXISTS demo_project(
               project TEXT PRIMARY KEY, revision INTEGER NOT NULL DEFAULT 1,
               paused INTEGER NOT NULL DEFAULT 0, choice INTEGER CHECK(choice IN (0,1))
             );
             CREATE TABLE IF NOT EXISTS demo_activity(
               id INTEGER PRIMARY KEY, project TEXT NOT NULL, revision INTEGER NOT NULL,
               event TEXT NOT NULL, choice INTEGER, observed_at INTEGER NOT NULL DEFAULT(unixepoch()),
               UNIQUE(project,revision)
             );
             CREATE INDEX IF NOT EXISTS demo_decisions ON demo_activity(project,revision)
               WHERE event='chosen';
             CREATE TABLE IF NOT EXISTS demo_start_view(
               id INTEGER PRIMARY KEY CHECK(id=1), version INTEGER NOT NULL,
               project TEXT NOT NULL, layout TEXT NOT NULL CHECK(layout IN ('board','graph'))
             );
             INSERT OR IGNORE INTO demo_start_view VALUES(1,1,'Atlas','board');
             CREATE TABLE IF NOT EXISTS demo_seen(
               project TEXT PRIMARY KEY, revision INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS demo_evidence(
               project TEXT NOT NULL, decision INTEGER NOT NULL, choice INTEGER NOT NULL,
               contract INTEGER NOT NULL, result TEXT NOT NULL,
               PRIMARY KEY(project,decision)
             );"
        )?;
        if !tx.query_row("SELECT EXISTS(SELECT 1 FROM demo_project)", [], |r| {
            r.get::<_, bool>(0)
        })? {
            let config = super::validate(include_bytes!("../../grand-line.toml"))?;
            if tx.execute(
                "UPDATE settings SET active=?1, revision=1 WHERE id=1 AND revision=0",
                [config],
            )? != 1
            {
                return Err("Use a dedicated walkthrough database".into());
            }
            for (project, points) in PROJECTS.into_iter().zip([45, 40, 15]) {
                Claim {
                    project,
                    unit: "prototype",
                    role: "implementation",
                    points,
                }
                .allocate(&tx, SCENARIO)?;
                tx.execute("INSERT INTO demo_project(project) VALUES(?1)", [project])?;
                tx.execute(
                    "INSERT INTO demo_activity(project,revision,event) VALUES(?1,1,'prototype')",
                    [project],
                )?;
            }
            if catch_up {
                for project in PROJECTS {
                    apply(&tx, project, 1, Command::Seen)?;
                }
                apply(&tx, "Relay", 1, Command::Choose(1))?;
                apply(&tx, "Prism", 1, Command::Choose(1))?;
                apply(&tx, "Atlas", 1, Command::Pause)?;
                apply(&tx, "Atlas", 2, Command::Resume)?;
            }
        }
        tx.commit()?;
        Ok(Self {
            instance: settings
                .0
                .query_row("SELECT hex(randomblob(16))", [], |row| row.get(0))?,
            db: settings.0,
            catch_up,
        })
    }

    /// Read before building a snapshot so a racing write can only cause an extra refresh.
    pub fn version(&self) -> Result<String> {
        // SQLite's data_version changes for other connections, total_changes for this one.
        let external: i64 = self
            .db
            .query_row("PRAGMA data_version", [], |row| row.get(0))?;
        Ok(format!(
            "{}-{external}-{}",
            self.instance,
            self.db.total_changes()
        ))
    }

    pub fn snapshot(&mut self) -> Result<Value> {
        let tx = self.db.transaction()?;
        let result = snapshot(&tx, self.catch_up)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn preview_route(&mut self, provider: &str, reserve: u8, points: u8) -> Result<Value> {
        let tx = self.db.transaction()?;
        let mut preview = Settings::preview_route(&tx, SCENARIO, provider, reserve, points)?;
        preview["workspace"] = workspace_id(&tx)?.into();
        tx.commit()?;
        Ok(preview)
    }

    /// Inclusive revision cursor keeps older pages stable as new actions arrive.
    pub fn history(&mut self, project: &str, through: i64, mode: History) -> Result<Value> {
        if !PROJECTS.contains(&project) || through < 1 {
            return Err("Invalid history cursor".into());
        }
        let tx = self.db.transaction()?;
        let workspace = workspace_id(&tx)?;
        // A fixed predicate lets SQLite use the partial index on chosen events.
        let filter = if mode == History::Decisions {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM demo_activity WHERE project=?1 AND revision=?2)",
                params![project, through],
                |row| row.get(0),
            )?;
            if !exists {
                return Err("Unknown history revision".into());
            }
            "AND a.event='chosen'"
        } else {
            ""
        };
        let mut rows = tx
            .prepare_cached(&format!(
                "SELECT a.revision,a.event,a.choice,a.observed_at,e.result
             FROM demo_activity a
             LEFT JOIN demo_evidence e ON e.project=a.project AND e.decision=a.revision
                AND e.choice=a.choice AND e.contract=?3
             WHERE a.project=?1 AND a.revision<=?2 {filter} ORDER BY a.revision DESC LIMIT 11",
            ))?
            .query_map(params![project, through, checks::CONTRACT], |row| {
                let choice: Option<u8> = row.get(2)?;
                let evidence = validated_result(project, choice, row.get(4)?);
                Ok(json!({
                    "revision": row.get::<_,i64>(0)?, "event": row.get::<_,String>(1)?,
                    "choice": choice, "observed_at": row.get::<_,i64>(3)?, "evidence": evidence
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if mode == History::All
            && rows
                .first()
                .is_none_or(|event| event["revision"] != through)
        {
            return Err("Unknown history revision".into());
        }
        let next = rows.get(10).and_then(|row| row["revision"].as_i64());
        rows.truncate(10);
        tx.commit()?;
        Ok(json!({"workspace":workspace,"events":rows,"next":next}))
    }

    pub fn act(&mut self, action: Action) -> Result<Value> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = workspace_id(&tx)?;
        match action.0 {
            Change::Project {
                workspace,
                project,
                revision,
                command,
            } if workspace == id && PROJECTS.contains(&project.as_str()) => {
                apply(&tx, &project, revision, command)?;
            }
            Change::Reserve {
                workspace,
                provider,
                policy,
                reserve,
            } if workspace == id => {
                if !Settings::set_reserve(&tx, SCENARIO, provider, policy, reserve)? {
                    return Err(ActionConflict.into());
                }
            }
            _ => return Err(ActionConflict.into()),
        }
        let result = snapshot(&tx, self.catch_up)?;
        tx.commit()?;
        Ok(result)
    }
}

fn apply(tx: &Transaction<'_>, project: &str, revision: i64, command: Command) -> Result<()> {
    let (paused, choice): (bool, Option<u8>) = tx
        .query_row(
            "SELECT paused,choice FROM demo_project WHERE project=?1 AND revision=?2",
            params![project, revision],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(ActionConflict)?;
    let (event, next_paused, next_choice) = match command {
        Command::StartView(view) => {
            let layout = match view.layout {
                Layout::Board => "board",
                Layout::Graph => "graph",
            };
            let changed = tx.execute(
                "UPDATE demo_start_view SET version=version+1,project=?1,layout=?2
                     WHERE id=1 AND version=?3 AND (project<>?1 OR layout<>?2)",
                params![project, layout, view.version],
            )?;
            if changed != 1 {
                return Err(ActionConflict.into());
            }
            return Ok(());
        }
        Command::Seen => {
            tx.execute(
                "INSERT INTO demo_seen(project,revision) VALUES(?1,?2)
                     ON CONFLICT(project) DO UPDATE SET revision=excluded.revision
                     WHERE demo_seen.revision < excluded.revision",
                params![project, revision],
            )?;
            return Ok(());
        }
        Command::Choose(index @ 0..=1) if !paused && choice.is_none() => {
            let result = checks::run(project, index);
            tx.execute(
                "INSERT INTO demo_evidence(project,decision,choice,contract,result)
                     VALUES(?1,?2,?3,?4,?5)",
                params![
                    project,
                    revision + 1,
                    index,
                    checks::CONTRACT,
                    result.to_string()
                ],
            )?;
            ("chosen", false, Some(index))
        }
        Command::Reopen if !paused && choice.is_some() => ("reopened", false, None),
        Command::Pause if !paused => ("paused", true, choice),
        Command::Resume if paused => ("resumed", false, choice),
        _ => return Err(ActionConflict.into()),
    };
    tx.execute(
        "UPDATE demo_project SET revision=revision+1,paused=?2,choice=?3 WHERE project=?1",
        params![project, next_paused, next_choice],
    )?;
    tx.execute(
        "INSERT INTO demo_activity(project,revision,event,choice) VALUES(?1,?2,?3,?4)",
        params![project, revision + 1, event, next_choice],
    )?;
    Ok(())
}

fn validated_result(name: &str, choice: Option<u8>, stored: Option<String>) -> Option<Value> {
    let index = choice.filter(|_| PROJECTS.contains(&name))?;
    let saved = serde_json::from_str::<Value>(&stored?).ok()?;
    (saved == checks::run(name, index)).then_some(saved)
}

fn workspace_id(tx: &Transaction<'_>) -> Result<String> {
    let id: String = tx.query_row(
        "SELECT identity FROM demo_workspace WHERE id=1",
        [],
        |row| row.get(0),
    )?;
    Ok(format!("{id}-{}", checks::CONTRACT))
}

fn snapshot(tx: &Transaction<'_>, catch_up: bool) -> Result<Value> {
    let capacity = Settings::report(tx, SCENARIO, None)?;
    let start_view = tx.query_row(
        "SELECT version,project,layout FROM demo_start_view WHERE id=1", [], |row| {
            Ok(json!({"version":row.get::<_,i64>(0)?, "project":row.get::<_,String>(1)?, "layout":row.get::<_,String>(2)?}))
        }
    )?;
    let projects = tx
        .prepare_cached(
            "SELECT p.project,p.revision,p.paused,p.choice,e.decision,e.result,
                    p.revision-coalesce(s.revision,0),a.observed_at,a.event,d.observed_at
                 FROM demo_project p
                 JOIN demo_activity a ON a.project=p.project AND a.revision=p.revision
                 LEFT JOIN demo_seen s ON s.project=p.project
                 LEFT JOIN demo_evidence e
                 ON e.project=p.project AND e.choice=p.choice AND e.contract=?1
                 AND e.decision=(SELECT max(revision) FROM demo_activity
                     WHERE project=p.project AND event='chosen')
                 LEFT JOIN demo_activity d ON d.project=e.project AND d.revision=e.decision
                 ORDER BY p.rowid",
        )?
        .query_map([checks::CONTRACT], |row| {
            let name: String = row.get(0)?;
            let choice: Option<u8> = row.get(3)?;
            let paused: bool = row.get(2)?;
            let stored: Option<String> = row.get(5)?;
            let evidence = validated_result(&name, choice, stored);
            Ok(json!({
                "unread":row.get::<_,i64>(6)?,"updated":row.get::<_,i64>(7)?,
                "latest":row.get::<_,String>(8)?,
                "checked_at":row.get::<_,Option<i64>>(9)?.filter(|_| evidence.is_some()),
                "evidence":evidence,"decision_revision":row.get::<_,Option<i64>>(4)?,
                "name":name,"revision":row.get::<_,i64>(1)?,
                "paused":paused,"choice":choice,
                "workflow":checks::workflow(&name,choice.is_some(),paused,evidence.as_ref())
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let activity = tx.prepare_cached("SELECT id,project,revision,event,choice,observed_at FROM demo_activity ORDER BY id DESC LIMIT 32")?
        .query_map([],|row|Ok(json!({
            "id":row.get::<_,i64>(0)?,"project":row.get::<_,String>(1)?,
            "revision":row.get::<_,i64>(2)?,"event":row.get::<_,String>(3)?,
            "choice":row.get::<_,Option<u8>>(4)?,"observed_at":row.get::<_,i64>(5)?
        })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(
        json!({"catch_up":catch_up, "start_view":start_view,"temporary":tx.path() == Some(""), "workspace":workspace_id(tx)?,"projects":projects,"activity":activity,"capacity":capacity}),
    )
}
