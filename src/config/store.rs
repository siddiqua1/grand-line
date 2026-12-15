//! One pending preview, the active configuration and one undo slot per workspace.
use super::{Config, preview, render};
use rusqlite::{Connection, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

pub struct Settings(pub(super) Connection);

// Only canonical enum names and numbers may cross into the embedded dashboard.
fn checked(raw: Option<String>) -> Result<Value> {
    let Some(raw) = raw else {
        return Ok(Value::Null);
    };
    let config: Config = serde_json::from_str(&raw).map_err(|_| "Invalid saved configuration")?;
    Ok(serde_json::from_str(&render(&config)?)?)
}

impl Settings {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings(
                id INTEGER PRIMARY KEY CHECK(id=1),
                revision INTEGER NOT NULL DEFAULT 0,
                active TEXT, previous TEXT, pending TEXT, ticket TEXT,
                can_undo INTEGER NOT NULL DEFAULT 0
             );
             INSERT OR IGNORE INTO settings(id) VALUES (1);
             CREATE TABLE IF NOT EXISTS cli_probe(
                provider TEXT PRIMARY KEY, checked_at INTEGER NOT NULL, outcome TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS simulated_claim(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            role TEXT NOT NULL, provider TEXT NOT NULL,
            points INTEGER NOT NULL CHECK(points BETWEEN 1 AND 100),
            revision INTEGER NOT NULL, fallback INTEGER NOT NULL,
            PRIMARY KEY(scenario, project, unit)
        );
        CREATE TABLE IF NOT EXISTS simulated_fallback(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            skipped TEXT NOT NULL,
            PRIMARY KEY(scenario, project, unit)
        );
        CREATE TABLE IF NOT EXISTS simulated_contract(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            revision INTEGER NOT NULL, gate TEXT NOT NULL, required TEXT NOT NULL,
            base TEXT, blob TEXT, pending TEXT,
            PRIMARY KEY(scenario,project,unit,revision)
        );
        CREATE TABLE IF NOT EXISTS simulated_verification(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            revision INTEGER NOT NULL, local INTEGER NOT NULL, reported INTEGER NOT NULL,
            PRIMARY KEY(scenario,project,unit,revision)
        );
        CREATE TABLE IF NOT EXISTS simulated_inspection_failure(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            revision INTEGER NOT NULL,
            PRIMARY KEY(scenario,project,unit,revision)
        );
        CREATE TABLE IF NOT EXISTS simulated_reassessment(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            contract INTEGER, policy INTEGER NOT NULL,
            PRIMARY KEY(scenario,project,unit)
        );
        CREATE TABLE IF NOT EXISTS simulated_capacity_block(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            contract INTEGER, requested INTEGER NOT NULL CHECK(requested BETWEEN 1 AND 100),
            PRIMARY KEY(scenario,project,unit)
        );
        CREATE TABLE IF NOT EXISTS simulated_handoff(
            scenario TEXT NOT NULL, project TEXT NOT NULL, unit TEXT NOT NULL,
            base TEXT NOT NULL, evidence TEXT NOT NULL, pending TEXT NOT NULL,
            successor TEXT, PRIMARY KEY(scenario,project,unit),
            UNIQUE(scenario,project,successor)
        );",
        )?;
        Ok(Self(db))
    }

    pub fn read_only(path: &Path) -> Result<Self> {
        Ok(Self(Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?))
    }

    pub fn active(&self) -> Result<String> {
        let active = checked(self.0.query_row(
            "SELECT active FROM settings WHERE id=1",
            [],
            |row| row.get(0),
        )?)?;
        Ok(if active.is_null() {
            "{}".into()
        } else {
            active.to_string()
        })
    }

    pub fn status(&self) -> Result<Value> {
        Self::read(&self.0)
    }

    fn read(db: &Connection) -> Result<Value> {
        let mut query = db.prepare(
            "SELECT revision,active,previous,pending,ticket,can_undo FROM settings WHERE id=1",
        )?;
        let mut rows = query.query([])?;
        let row = rows.next()?.ok_or("Missing configuration state")?;
        Ok(json!({
            "revision":row.get::<_,i64>(0)?,
            "active":checked(row.get(1)?)?,
            "rollback_target":checked(row.get(2)?)?,
            "pending":checked(row.get(3)?)?,
            "ticket":row.get::<_,Option<String>>(4)?,
            "can_rollback":row.get::<_,bool>(5)?
        }))
    }

    pub fn stage(&mut self, source: &str) -> Result<Value> {
        let settings = preview(source)?;
        self.change(
            "UPDATE settings SET pending=?1,ticket=lower(hex(randomblob(16))) WHERE id=1",
            params![settings],
        )
    }

    pub fn activate(&mut self, ticket: &str) -> Result<Value> {
        self.change(
            "UPDATE settings SET previous=active,active=pending,can_undo=1,
                     revision=revision+1,pending=NULL,ticket=NULL
                     WHERE id=1 AND pending IS NOT NULL AND ticket=?1",
            params![ticket],
        )
    }

    pub fn rollback(&mut self, revision: i64) -> Result<Value> {
        self.change(
            "UPDATE settings SET active=previous,previous=NULL,can_undo=0,
                     revision=revision+1,pending=NULL,ticket=NULL
                     WHERE id=1 AND revision=?1 AND can_undo=1",
            params![revision],
        )
    }

    fn change(&mut self, sql: &str, args: impl rusqlite::Params) -> Result<Value> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute(sql, args)? != 1 {
            return Err("Stale preview or unavailable rollback. Check config status.".into());
        }
        let status = Self::read(&tx)?;
        tx.commit()?;
        Ok(status)
    }
}
