//! One local approval exercise. Read-only clients never gain decision authority.
use rusqlite::{Connection, OptionalExtension, params};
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

#[derive(Debug, Serialize)]
pub struct Page {
    pub events: Vec<Snapshot>,
    pub head: i64,
    pub reset: bool,
}

fn snapshot(row: &rusqlite::Row<'_>) -> rusqlite::Result<Snapshot> {
    Ok(Snapshot {
        revision: row.get(0)?,
        state: row.get(1)?,
        goal: row.get(2)?,
        observed_at: row.get(3)?,
    })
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
            snapshot,
        )?)
    }

    /// New clients start with recent context. Existing clients can replay every missed revision.
    pub fn page(&self, after: Option<i64>) -> Result<Page> {
        let head: i64 = self.0.query_row(
            "SELECT coalesce(max(revision),0) FROM checkpoint",
            [],
            |row| row.get(0),
        )?;
        let reset = after.is_none_or(|cursor| cursor > head);
        let start = if reset {
            (head - 8).max(0)
        } else {
            after.unwrap_or_default()
        };
        // Rows are append-only. The upper bound keeps a concurrent append in the next page.
        let events = self
            .0
            .prepare(
                "SELECT revision,state,goal,observed_at FROM checkpoint
             WHERE revision > ?1 AND revision <= ?2 ORDER BY revision LIMIT 32",
            )?
            .query_map(params![start, head], snapshot)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Page {
            events,
            head,
            reset,
        })
    }

    pub fn propose(&mut self, goal: &str) -> Result<Snapshot> {
        if goal.trim().is_empty() || goal.len() > 500 || goal.chars().any(char::is_control) {
            return Err("Use a single line goal of 1 to 500 bytes".into());
        }
        Ok(self.0.query_row(
            "INSERT INTO checkpoint(state,goal) VALUES('Awaiting decision',?1)
             RETURNING revision,state,goal,observed_at",
            [goal],
            snapshot,
        )?)
    }

    pub fn decide(&mut self, revision: i64, accept: bool) -> Result<Snapshot> {
        let state = if accept {
            "Ready for probe"
        } else {
            "Declined"
        };
        Ok(self
            .0
            .query_row(
                "INSERT INTO checkpoint(state,goal)
             SELECT ?1,goal FROM checkpoint WHERE state='Awaiting decision'
             AND revision=?2 AND revision=(SELECT max(revision) FROM checkpoint)
             RETURNING revision,state,goal,observed_at",
                params![state, revision],
                snapshot,
            )
            .optional()?
            .ok_or("Decision is stale or already resolved")?)
    }

    /// The probe is side-effect free. Discard its result if the goal changed.
    pub fn verify(&mut self, revision: i64) -> Result<Snapshot> {
        let current = self.latest()?;
        if current.state != "Ready for probe" || current.revision != revision {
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
        Ok(self.0.query_row(
            "INSERT INTO checkpoint(state,goal)
             SELECT ?1,goal FROM checkpoint WHERE revision=?2 AND revision=(SELECT max(revision) FROM checkpoint)
             RETURNING revision,state,goal,observed_at",params![state,revision],snapshot
        ).optional()?.ok_or("Goal changed while probing")?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_is_bounded_and_exclusive() -> Result<()> {
        let mut db = Checkpoint::open(Path::new(":memory:"))?;
        assert!(db.page(None)?.events.is_empty());
        for i in 1..=40 {
            assert_eq!(db.propose("goal")?.revision, i);
        }
        let recent = db.page(None)?;
        assert!(recent.reset);
        assert_eq!(recent.events[0].revision, 33);
        let first = db.page(Some(0))?;
        assert_eq!(first.head, 40);
        assert_eq!(first.events.len(), 32);
        let rest = db.page(Some(first.events.last().unwrap().revision))?;
        assert_eq!(rest.events.len(), 8);
        assert_eq!(rest.events[0].revision, 33);
        assert!(db.page(Some(40))?.events.is_empty());
        assert!(db.page(Some(41))?.reset);
        Ok(())
    }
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
