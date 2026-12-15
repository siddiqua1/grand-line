//! Local, synthetic capacity and dispatch experiment. No provider credentials.
use rusqlite::{Connection, Result, TransactionBehavior, params};
use serde::Serialize;
use std::path::Path;

pub struct Journal(Connection);

#[derive(Debug, Serialize)]
pub struct Event {
    pub id: i64,
    pub recipient: String,
    pub body: String,
}

impl Journal {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS pool(
               name TEXT PRIMARY KEY, remaining INTEGER NOT NULL,
               reserve INTEGER NOT NULL CHECK(reserve>=0 AND remaining>=reserve));
             CREATE TABLE IF NOT EXISTS claim(
               unit TEXT PRIMARY KEY, route TEXT NOT NULL REFERENCES pool(name),
               state TEXT NOT NULL CHECK(state IN ('claimed','unknown','verified')));
             CREATE TABLE IF NOT EXISTS event(
               id INTEGER PRIMARY KEY, unit TEXT NOT NULL REFERENCES claim(unit),
               recipient TEXT NOT NULL, body TEXT NOT NULL,
               UNIQUE(unit,recipient,body));
             INSERT OR IGNORE INTO pool VALUES ('primary',20,20),('alternate',50,10);",
        )?;
        Ok(Self(db))
    }

    /// Claim once. A replay or exhausted pool leaves all balances unchanged.
    pub fn claim(&mut self, unit: &str, cost: u32) -> Result<Option<String>> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let added = tx.execute(
            "INSERT INTO claim
             SELECT ?1,name,'claimed' FROM pool
             WHERE remaining-reserve>=?2 AND NOT EXISTS(SELECT 1 FROM claim WHERE unit=?1)
             ORDER BY name='primary' DESC LIMIT 1",
            params![unit, cost],
        )?;
        if added == 0 {
            return Ok(None);
        }
        let route: String = tx.query_row("SELECT route FROM claim WHERE unit=?1", [unit], |r| {
            r.get(0)
        })?;
        tx.execute(
            "UPDATE pool SET remaining=remaining-?1 WHERE name=?2",
            params![cost, route],
        )?;
        tx.execute(
            "INSERT INTO event(unit,recipient,body) VALUES(?1,'worker',?2)",
            params![unit, format!("{unit} assigned to {route}")],
        )?;
        tx.commit()?;
        Ok(Some(route))
    }

    /// Call on an exclusive restart. An interrupted attempt needs reconciliation.
    pub fn recover(&mut self) -> Result<usize> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let count = tx.execute("UPDATE claim SET state='unknown' WHERE state='claimed'", [])?;
        tx.execute("INSERT OR IGNORE INTO event(unit,recipient,body)
                    SELECT unit,'owner',unit || ' needs reconciliation' FROM claim WHERE state='unknown'",[])?;
        tx.commit()?;
        Ok(count)
    }

    pub fn finish(&mut self, unit: &str, evidence: &str) -> Result<bool> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute(
            "UPDATE claim SET state='verified' WHERE unit=?1 AND state='claimed'",
            [unit],
        )? == 0
        {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO event(unit,recipient,body) VALUES(?1,'reviewer',?2)",
            params![unit, evidence],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn events(&self, recipient: &str, after: i64) -> Result<Vec<Event>> {
        self.0.prepare("SELECT id,recipient,body FROM event WHERE recipient=?1 AND id>?2 ORDER BY id LIMIT 100")?
        .query_map(params![recipient,after],|row|Ok(Event{id:row.get(0)?,recipient:row.get(1)?,body:row.get(2)?}))?.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserve_and_replay() -> Result<()> {
        let mut db = Journal::open(Path::new(":memory:"))?;
        assert_eq!(db.claim("A", 30)?.as_deref(), Some("alternate"));
        assert!(db.claim("A", 10)?.is_none());
        assert!(db.claim("B", 11)?.is_none());
        assert!(db.claim("B", 10)?.is_some());
        assert!(db.claim("C", 1)?.is_none());
        assert!(db.finish("A", "gate passed")?);
        assert!(!db.finish("A", "gate passed")?);
        let events = db.events("reviewer", 0)?;
        assert_eq!(events.len(), 1);
        assert!(db.events("reviewer", events[0].id)?.is_empty());
        assert_eq!(db.events("worker", 0)?.len(), 2);
        Ok(())
    }
    #[test]
    fn uncertainty_blocks_replay() -> Result<()> {
        let mut db = Journal::open(Path::new(":memory:"))?;
        db.claim("A", 10)?;
        assert_eq!(db.recover()?, 1);
        assert_eq!(db.recover()?, 0);
        assert!(!db.finish("A", "late")?);
        assert!(db.claim("A", 10)?.is_none());
        assert_eq!(db.events("owner", 0)?.len(), 1);
        Ok(())
    }
}
