//! One local approval exercise. Read-only clients never gain decision authority.
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::{
    error::Error,
    fs::File,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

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

pub struct Checkpoint(Connection, Option<File>);

const RUNNING: &str = "Git probe started";
const STOPPING: &str = "Git probe cancellation requested";
const CANCELLED: &str = "Git probe cancelled";
const UNKNOWN: &str = "Git probe outcome unknown";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Probe {
    Passed,
    Failed,
    Unavailable,
    Timeout,
    Cancelled,
    Unknown,
}

impl Probe {
    fn git_state(self) -> &'static str {
        match self {
            Self::Passed => "Git version probe passed",
            Self::Failed => "Git version probe failed",
            Self::Unavailable => "Git probe could not start",
            Self::Timeout => "Git probe timed out",
            Self::Cancelled => CANCELLED,
            Self::Unknown => UNKNOWN,
        }
    }
}

pub(crate) fn run_probe(
    command: &mut Command,
    limit: Duration,
    mut cancelled: impl FnMut() -> Result<bool>,
) -> Probe {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let Ok(mut child) = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Probe::Unavailable;
    };
    let started = Instant::now();
    let outcome = loop {
        match cancelled() {
            Ok(true) => break Some(Probe::Cancelled),
            Err(_) => break Some(Probe::Unknown),
            Ok(false) => {}
        }
        #[cfg(target_os = "linux")]
        {
            // Keep the group leader unreaped until cleanup so its PID cannot be reused.
            use rustix::process::{Pid, WaitIdOptions as Flags, waitid};
            match waitid(
                rustix::process::WaitId::Pid(Pid::from_child(&child)),
                Flags::EXITED | Flags::NOHANG | Flags::NOWAIT,
            ) {
                Ok(Some(_)) => break None,
                Ok(None) => {}
                Err(rustix::io::Errno::INTR) => {}
                Err(rustix::io::Errno::CHILD) => return Probe::Unknown,
                Err(_) => break Some(Probe::Unknown),
            }
        }
        #[cfg(not(target_os = "linux"))]
        match child.try_wait() {
            Ok(Some(status)) => return exit_state(status),
            Ok(None) => {}
            Err(_) => break Some(Probe::Unknown),
        }
        let remaining = limit.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            break Some(Probe::Timeout);
        }
        thread::sleep(remaining.min(Duration::from_millis(40)));
    };
    #[cfg(target_os = "linux")]
    let stopped = {
        use rustix::process::{Pid, Signal, kill_process_group};
        kill_process_group(Pid::from_child(&child), Signal::KILL).is_ok()
    };
    #[cfg(not(target_os = "linux"))]
    let stopped = child.kill().is_ok();
    if !stopped {
        let _ = child.try_wait();
        return Probe::Unknown;
    }
    match child.wait() {
        Ok(status) => outcome.unwrap_or_else(|| exit_state(status)),
        Err(_) => Probe::Unknown,
    }
}

fn exit_state(status: std::process::ExitStatus) -> Probe {
    if status.success() {
        Probe::Passed
    } else {
        Probe::Failed
    }
}

impl Checkpoint {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS checkpoint(
            revision INTEGER PRIMARY KEY, state TEXT NOT NULL, goal TEXT NOT NULL,
            observed_at INTEGER NOT NULL DEFAULT (unixepoch()))",
        )?;
        // Keep this separate from SQLite's own byte-range locks.
        let lock = if path == Path::new(":memory:") {
            None
        } else {
            Some(
                File::options()
                    .create(true)
                    .truncate(false)
                    .write(true)
                    .open(path.with_added_extension("probe-lock"))?,
            )
        };
        Ok(Self(db, lock))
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
            "INSERT INTO checkpoint(state,goal)
             SELECT 'Awaiting decision',?1 WHERE NOT EXISTS(
                SELECT 1 FROM checkpoint WHERE revision=(SELECT max(revision) FROM checkpoint) AND state IN (?2,?3))
             RETURNING revision,state,goal,observed_at",
            params![goal,RUNNING,STOPPING], snapshot,
        ).optional()?.ok_or("Finish or recover the active probe before replacing this goal")?)
    }

    fn transition(&self, revision: i64, expected: &str, next: &str) -> Result<Snapshot> {
        Ok(self
            .0
            .query_row(
                "INSERT INTO checkpoint(state,goal)
             SELECT ?1,goal FROM checkpoint WHERE state=?2
             AND revision=?3 AND revision=(SELECT max(revision) FROM checkpoint)
             RETURNING revision,state,goal,observed_at",
                params![next, expected, revision],
                snapshot,
            )
            .optional()?
            .ok_or("Revision is stale or in the wrong state")?)
    }

    pub fn decide(&mut self, revision: i64, accept: bool) -> Result<Snapshot> {
        self.transition(
            revision,
            "Awaiting decision",
            if accept {
                "Ready for probe"
            } else {
                "Declined"
            },
        )
    }

    fn exclusive(&self, action: impl FnOnce() -> Result<Snapshot>) -> Result<Snapshot> {
        let Some(lock) = &self.1 else { return action() };
        lock.try_lock()?;
        let result = action();
        lock.unlock()?;
        result
    }

    pub fn cancel(&mut self, revision: i64) -> Result<Snapshot> {
        self.transition(revision, RUNNING, STOPPING)
    }

    pub fn verify(&mut self, revision: i64) -> Result<Snapshot> {
        self.exclusive(|| {
            let claim = self.transition(revision, "Ready for probe", RUNNING)?;
            let outcome = run_probe(
                Command::new("git").arg("--version"),
                Duration::from_secs(5),
                || Ok(self.latest()?.revision != claim.revision),
            )
            .git_state();
            // Serialize a last-moment cancellation with publication of the result.
            let tx = rusqlite::Transaction::new_unchecked(
                &self.0,
                rusqlite::TransactionBehavior::Immediate,
            )?;
            let latest = self.latest()?;
            let result = if latest.state == STOPPING && latest.revision == claim.revision + 1 {
                self.transition(
                    latest.revision,
                    STOPPING,
                    if outcome == UNKNOWN {
                        UNKNOWN
                    } else {
                        CANCELLED
                    },
                )?
            } else {
                self.transition(claim.revision, RUNNING, outcome)?
            };
            tx.commit()?;
            Ok(result)
        })
    }

    /// Loss of the supervisor proves neither success nor termination of its child.
    pub fn recover(&mut self, revision: i64) -> Result<Snapshot> {
        self.exclusive(|| {
            let current = self.latest()?;
            if !matches!(current.state.as_str(), RUNNING | STOPPING) {
                return Err("Expected a pending probe".into());
            }
            self.transition(revision, &current.state, UNKNOWN)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_claim_is_never_replayed() -> Result<()> {
        let path = std::env::current_dir()?.join(format!(
            "interrupted-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut supervisor = Checkpoint::open(&path)?;
        let mut observer = Checkpoint::open(&path)?;
        supervisor.propose("Git")?;
        supervisor.decide(1, true)?;
        supervisor.exclusive(|| {
            let claim = supervisor.transition(2, "Ready for probe", RUNNING)?;
            assert!(observer.recover(claim.revision).is_err());
            assert!(observer.verify(2).is_err());
            assert!(observer.propose("replacement").is_err());
            Ok(claim)
        })?;
        drop(supervisor);
        drop(observer);
        let mut db = Checkpoint::open(&path)?;
        assert!(db.verify(2).is_err());
        assert!(db.recover(2).is_err());
        assert_eq!(db.recover(3)?.state, UNKNOWN);
        assert!(db.recover(3).is_err());
        assert!(db.verify(4).is_err());
        assert_eq!(db.propose("new attempt")?.state, "Awaiting decision");
        drop(db);
        std::fs::remove_file(&path)?;
        std::fs::remove_file(path.with_added_extension("probe-lock"))?;
        Ok(())
    }

    #[test]
    fn interrupted_cancellation_needs_reconciliation() -> Result<()> {
        let mut db = Checkpoint::open(Path::new(":memory:"))?;
        db.propose("Git")?;
        db.decide(1, true)?;
        db.transition(2, "Ready for probe", RUNNING)?;
        db.cancel(3)?;
        assert!(db.propose("replacement").is_err());
        assert!(db.recover(3).is_err());
        assert_eq!(db.recover(4)?.state, UNKNOWN);
        assert!(db.verify(2).is_err());
        Ok(())
    }

    #[test]
    fn completed_claim_is_single_use() -> Result<()> {
        let mut db = Checkpoint::open(Path::new(":memory:"))?;
        db.propose("Git")?;
        db.decide(1, true)?;
        assert_eq!(db.verify(2)?.state, "Git version probe passed");
        let events = db.page(Some(2))?.events;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].state, RUNNING);
        assert!(db.verify(2).is_err());
        assert!(db.recover(3).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn hanging_probe_times_out() {
        let before = Instant::now();
        assert_eq!(
            run_probe(
                Command::new("sleep").arg("10"),
                Duration::from_millis(50),
                || Ok(false)
            ),
            Probe::Timeout
        );
        assert!(before.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn launch_failure_is_distinct_from_timeout() {
        assert_eq!(
            run_probe(
                &mut Command::new("./nonexistent-grand-line-fixture"),
                Duration::from_secs(1),
                || Ok(false)
            ),
            Probe::Unavailable
        );
    }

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
