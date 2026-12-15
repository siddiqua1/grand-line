use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Workspace(PathBuf);

impl Workspace {
    fn new(case: &str) -> Self {
        let dir = std::env::current_dir()
            .unwrap()
            .join(format!("settings-{case}-{}.sqlite.d", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn invoke(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_grand-line"))
            .current_dir(&self.0)
            .arg("config")
            .args(args)
            .output()
            .unwrap()
    }

    fn config(&self, args: &[&str]) -> Value {
        let output = self.invoke(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn stage(&self, layout: &str) -> String {
        let source = include_str!("../grand-line.toml").replace("fleet", layout);
        fs::write(self.0.join("source.toml"), source).unwrap();
        let status = self.config(&["stage", "source.toml"]);
        assert_eq!(status["pending"]["layout"], layout);
        status["ticket"].as_str().unwrap().to_owned()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn activation_survives_source_removal_and_returns_to_defaults() {
    let workspace = Workspace::new("offline");
    let ticket = workspace.stage("focus");
    fs::remove_file(workspace.0.join("source.toml")).unwrap();
    assert!(workspace.config(&["status"])["active"].is_null());
    let activated = workspace.config(&["activate", &ticket]);
    assert_eq!(activated["active"]["layout"], "focus");
    assert_eq!(activated["active"]["provider_reserves"]["codex"], 20);
    assert!(!workspace.invoke(&["activate", &ticket]).status.success());
    assert_eq!(workspace.config(&["status"]), activated);
    let restored = workspace.config(&["rollback", "1"]);
    assert!(restored["active"].is_null());
    assert_eq!(restored["revision"], 2);
    assert_eq!(restored["can_rollback"], false);
    assert!(!workspace.invoke(&["rollback", "2"]).status.success());
}

#[test]
fn newer_previews_and_rollback_invalidate_stale_actions() {
    let workspace = Workspace::new("revision");
    let stale = workspace.stage("fleet");
    let first = workspace.stage("focus");
    assert!(!workspace.invoke(&["activate", &stale]).status.success());
    let original = workspace.config(&["activate", &first]);
    let next = workspace.stage("review");
    let second = workspace.config(&["activate", &next]);
    assert_eq!(second["rollback_target"], original["active"]);
    assert!(!workspace.invoke(&["rollback", "1"]).status.success());
    assert_eq!(workspace.config(&["status"]), second);
    let pending = workspace.stage("fleet");
    let restored = workspace.config(&["rollback", "2"]);
    assert_eq!(restored["active"], original["active"]);
    assert!(!workspace.invoke(&["activate", &pending]).status.success());
}

#[test]
fn invalid_input_never_enters_saved_settings_or_diagnostics() {
    let workspace = Workspace::new("invalid");
    workspace.stage("focus");
    let before = workspace.config(&["status"]);
    fs::write(
        workspace.0.join("invalid.toml"),
        "hook = 'forbidden-marker'",
    )
    .unwrap();
    let output = workspace.invoke(&["stage", "invalid.toml"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("forbidden-marker"));
    assert_eq!(workspace.config(&["status"]), before);
}
