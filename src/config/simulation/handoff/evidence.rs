//! Observe one fixed artifact in an explicitly selected local fixture repository.
use super::Result;
use serde::Deserialize;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
};

const FILE: &str = "grand-line-evidence.json";
const LIMIT: u64 = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Check {
    pub name: String,
    passed: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub scenario: String,
    pub contract: i64,
    pub gate: String,
    pub checks: Vec<Check>,
    project: String,
    unit: String,
}

pub(super) struct Pin {
    pub record: Record,
    pub base: String,
    pub evidence: String,
}

fn git(repo: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String> {
    let mut command = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    let mut child = command
        .current_dir(repo)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_ALLOW_PROTOCOL", "")
        .args([
            "--no-replace-objects",
            "--no-lazy-fetch",
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let written = child
        .stdin
        .take()
        .unwrap()
        .write_all(input.unwrap_or_default());
    let output = child.wait_with_output()?;
    if !output.status.success() || written.is_err() {
        return Err("Git evidence lookup failed".into());
    }
    Ok(String::from_utf8(output.stdout)
        .map_err(|_| "Invalid Git response")?
        .trim_end()
        .to_owned())
}

pub(super) fn inspect(repo: &Path, project: &str, unit: &str) -> Result<Pin> {
    if !repo.join(".git").exists() || !git(repo, &["rev-parse", "--show-prefix"], None)?.is_empty()
    {
        return Err("Expected a Git worktree root".into());
    }
    let head = git(repo, &["rev-parse", "--verify", "HEAD^{commit}"], None)?;
    let file = repo.join(FILE);
    let metadata = file
        .symlink_metadata()
        .map_err(|_| "Missing evidence file")?;
    if !metadata.is_file() || metadata.len() > LIMIT {
        return Err("Expected a regular evidence file up to 4 KiB".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(file)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("Evidence exceeds 4 KiB".into());
    }
    let record: Record = serde_json::from_slice(&bytes).map_err(|_| "Invalid evidence record")?;
    if record.project != project
        || record.unit != unit
        || record.checks.is_empty()
        || record.checks.iter().any(|check| !check.passed)
    {
        return Err("Evidence must record a pass for the requested project and unit".into());
    }
    let blob = git(repo, &["hash-object", "--stdin"], Some(&bytes))?;
    let committed = git(repo, &["ls-tree", &head, "--", FILE], None)?;
    let staged = git(repo, &["ls-files", "--stage", "--", FILE], None)?;
    if committed != format!("100644 blob {blob}\t{FILE}")
        || staged != format!("100644 {blob} 0\t{FILE}")
    {
        return Err("Evidence differs between HEAD, index and working file".into());
    }
    if git(repo, &["rev-parse", "--verify", "HEAD^{commit}"], None)? != head {
        return Err("HEAD changed during evidence inspection".into());
    }
    Ok(Pin {
        record,
        base: format!("git:{head}"),
        evidence: blob,
    })
}
