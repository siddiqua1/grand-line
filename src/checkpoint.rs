//! One local approval exercise. Read-only clients never gain decision authority.
use rusqlite::{Connection, TransactionBehavior, params};
use serde::Serialize;
use std::{error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub revision: i64,
    pub state: String,
    pub goal: String,
    pub observed_at: i64,
}

pub struct Checkpoint(Connection);

impl Checkpoint {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS checkpoint(
            revision INTEGER PRIMARY KEY, state TEXT NOT NULL, goal TEXT NOT NULL,
            observed_at INTEGER NOT NULL DEFAULT (unixepoch()))",
        )?;
        Ok(Self(db))
    }

    pub fn latest(&self) -> Result<Snapshot> {
        Ok(self.0.query_row(
            "SELECT revision,state,goal,observed_at FROM checkpoint ORDER BY revision DESC LIMIT 1",
            [],
            |r| {
                Ok(Snapshot {
                    revision: r.get(0)?,
                    state: r.get(1)?,
                    goal: r.get(2)?,
                    observed_at: r.get(3)?,
                })
            },
        )?)
    }

    pub fn propose(&mut self, goal: &str) -> Result<Snapshot> {
        if goal.trim().is_empty() || goal.len() > 500 || goal.chars().any(char::is_control) {
            return Err("Use a single line goal of 1 to 500 bytes".into());
        }
        self.0.execute(
            "INSERT INTO checkpoint(state,goal) VALUES('Awaiting decision',?1)",
            [goal],
        )?;
        self.latest()
    }

    pub fn decide(&mut self, revision: i64, accept: bool) -> Result<Snapshot> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = if accept {
            "Ready for probe"
        } else {
            "Declined"
        };
        let rows = tx.execute(
            "INSERT INTO checkpoint(state,goal)
            SELECT ?1,goal FROM checkpoint WHERE state='Awaiting decision'
            AND revision=?2 AND revision=(SELECT max(revision) FROM checkpoint)",
            params![state, revision],
        )?;
        if rows != 1 {
            return Err("Decision is stale or already resolved".into());
        }
        tx.commit()?;
        self.latest()
    }

    /// The probe is side-effect free. Discard its result if the goal changed.
    pub fn verify(&mut self, revision: i64) -> Result<Snapshot> {
        let snapshot = self.latest()?;
        if snapshot.state != "Ready for probe" || snapshot.revision != revision {
            return Err("Expected an approved revision".into());
        }
        let passed = std::process::Command::new("git")
            .arg("--version")
            .output()?
            .status
            .success();
        let state = if passed {
            "Git version probe passed"
        } else {
            "Git version probe failed"
        };
        let rows=self.0.execute("INSERT INTO checkpoint(state,goal)
            SELECT ?1,goal FROM checkpoint WHERE revision=?2 AND revision=(SELECT max(revision) FROM checkpoint)",params![state,revision])?;
        if rows != 1 {
            return Err("Goal changed while probing".into());
        }
        self.latest()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_invalidates_old_decisions_and_results() -> Result<()> {
        let mut db = Checkpoint::open(Path::new(":memory:"))?;
        let first = db.propose("initial")?;
        let next = db.propose("changed")?;
        assert!(db.decide(first.revision, true).is_err());
        let approved = db.decide(next.revision, true)?;
        assert!(db.decide(next.revision, false).is_err());
        db.propose("changed again")?;
        assert!(db.verify(approved.revision).is_err());
        assert_eq!(db.latest()?.goal, "changed again");
        Ok(())
    }
}
