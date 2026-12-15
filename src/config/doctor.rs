//! Explicit local version checks. Reports only read the last saved batch.
use super::Settings;
use crate::checkpoint::{Probe, run_probe};
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::{Value, json};
use std::{
    error::Error,
    path::Path,
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const TOOLS: [(&str, &str); 6] = [
    ("git", "git"),
    ("codex", "codex"),
    ("antigravity", "agy"),
    ("opencode", "opencode"),
    ("claude", "claude"),
    ("pi", "pi"),
];

pub fn doctor(
    save: Option<&Path>,
    target: Option<&str>,
) -> Result<Vec<(&'static str, &'static str)>> {
    let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut results = Vec::new();
    for (provider, cli) in TOOLS {
        if target.is_some_and(|name| name != provider && name != cli) {
            continue;
        }
        let outcome = match run_probe(
            Command::new(cli).arg("--version"),
            Duration::from_secs(5),
            || Ok(false),
        ) {
            Probe::Passed => "passed",
            Probe::Failed => "failed",
            Probe::Unavailable => "unavailable",
            Probe::Timeout => "timeout",
            Probe::Cancelled | Probe::Unknown => "unknown",
        };
        results.push((provider, cli, outcome));
    }
    if results.is_empty() {
        return Err("Expected git, codex, antigravity (agy), opencode, claude or pi".into());
    }
    if let Some(path) = save {
        let mut settings = Settings::open(path)?;
        let tx = settings.0.transaction()?;
        for (provider, _, outcome) in &results {
            tx.execute("INSERT INTO cli_probe(provider,checked_at,outcome) VALUES(?1,?2,?3)
                ON CONFLICT(provider) DO UPDATE SET checked_at=excluded.checked_at,outcome=excluded.outcome
                WHERE checked_at<=excluded.checked_at OR checked_at>unixepoch()",params![provider,started,outcome])?;
        }
        tx.commit()?;
    }
    Ok(results
        .into_iter()
        .map(|(_, cli, outcome)| (cli, outcome))
        .collect())
}

pub(super) fn cached(tx: &Transaction<'_>) -> Result<Value> {
    let mut query = tx.prepare_cached(
        "SELECT checked_at, CASE
        WHEN unixepoch()-checked_at NOT BETWEEN 0 AND 899 THEN 'stale'
        WHEN outcome IN ('passed','failed','unavailable','timeout') THEN outcome
        ELSE 'unknown' END FROM cli_probe WHERE provider=?1",
    )?;
    let mut probes = json!({});
    for (provider, _) in TOOLS {
        probes[provider] = query
            .query_row([provider], |row| {
                Ok(json!({
                    "checked_at":row.get::<_,i64>(0)?, "state":row.get::<_,String>(1)?
                }))
            })
            .optional()?
            .unwrap_or_else(|| json!({"checked_at":null,"state":"unknown"}));
    }
    Ok(probes)
}
