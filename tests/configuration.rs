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

impl Workspace {
    fn simulation(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_grand-line"));
        cmd.current_dir(&self.0)
            .args(["simulate", "trial"])
            .args(args);
        cmd
    }
    fn simulate(&self, args: &[&str]) -> Value {
        let output = self.simulation(args).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }
    fn activate_example(&self) {
        let ticket = self.stage("fleet");
        self.config(&["activate", &ticket]);
    }
}

#[test]
fn explicit_fallback_respects_shared_reserves_and_replay() {
    let workspace = Workspace::new("fallback");
    workspace.activate_example();
    let first = workspace.simulate(&["claim", "atlas", "one", "implementation", "90"]);
    assert_eq!(first["decision"]["provider"], "antigravity");
    let request = ["claim", "relay", "one", "implementation", "80"];
    let second = workspace.simulate(&request);
    assert_eq!(second["decision"]["provider"], "codex");
    assert_eq!(second["decision"]["fallback"], true);
    assert_eq!(second["decision"]["skipped"][0]["available"], 0);
    assert_eq!(second["balances"]["codex"]["reserved"], 20);
    let replay = workspace.simulate(&request);
    assert_eq!(replay["decision"]["state"], "replay");
    assert_eq!(replay["balances"], second["balances"]);
    let blocked = workspace.simulate(&["claim", "relay", "two", "review", "1"]);
    assert_eq!(blocked["decision"]["state"], "blocked");
    assert_eq!(
        blocked["projects"],
        serde_json::json!({"atlas":{"antigravity":90},"relay":{"codex":80}})
    );
}

#[test]
fn concurrent_claims_cannot_spend_a_reserved_point() {
    let workspace = Workspace::new("race");
    workspace.activate_example();
    let workers: Vec<_> = (0..8)
        .map(|i| {
            Command::new(env!("CARGO_BIN_EXE_grand-line"))
                .current_dir(&workspace.0)
                .args([
                    "simulate",
                    "trial",
                    "claim",
                    &format!("project-{i}"),
                    "unit",
                    "review",
                    "20",
                ])
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut winners = 0;
    for worker in workers {
        let output = worker.wait_with_output().unwrap();
        assert!(output.status.success());
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        match report["decision"]["state"].as_str() {
            Some("claimed") => winners += 1,
            Some("blocked") => {}
            _ => panic!("Unexpected decision"),
        }
    }
    assert_eq!(winners, 4);
    let final_state = workspace.simulate(&["status"]);
    assert_eq!(final_state["balances"]["codex"]["used"], 80);
    assert_eq!(final_state["balances"]["antigravity"]["used"], 0);
}

#[test]
fn activation_changes_future_capacity_without_repricing_old_claims() {
    let workspace = Workspace::new("policy");
    workspace.activate_example();
    let original = ["claim", "atlas", "one", "review", "60"];
    workspace.simulate(&original);
    let settings = include_str!("../grand-line.toml").replace("codex = 20", "codex = 70");
    fs::write(workspace.0.join("raised.toml"), settings).unwrap();
    let stage = workspace.config(&["stage", "raised.toml"]);
    assert_eq!(
        workspace.simulate(&["status"])["balances"]["codex"]["available"],
        20
    );
    workspace.config(&["activate", stage["ticket"].as_str().unwrap()]);
    assert_eq!(workspace.simulate(&original)["decision"]["revision"], 1);
    let next = ["claim", "atlas", "two", "review", "20"];
    assert_eq!(workspace.simulate(&next)["decision"]["state"], "blocked");
    workspace.config(&["rollback", "2"]);
    let result = workspace.simulate(&next);
    assert_eq!(result["decision"]["revision"], 3);
    assert_eq!(result["balances"]["codex"]["used"], 80);
}

#[test]
fn read_only_report_tracks_one_scenario_and_cannot_claim() {
    use grand_line::config::{Claim, Settings};
    let workspace = Workspace::new("report");
    workspace.activate_example();
    let mut reader = Settings::read_only(&workspace.0.join("grand-line-settings.sqlite")).unwrap();
    assert_eq!(
        reader.simulate("trial", None).unwrap()["recent"],
        serde_json::json!([])
    );
    for n in 0..12 {
        workspace.simulate(&["claim", "atlas", &n.to_string(), "review", "1"]);
    }
    let report = reader.simulate("trial", None).unwrap();
    assert_eq!(report["recent"].as_array().unwrap().len(), 10);
    assert_eq!(report["recent"][0]["unit"], "11");
    assert_eq!(report["recent"][9]["unit"], "2");
    assert_eq!(report["projects"]["atlas"]["codex"], 12);
    assert!(
        reader
            .simulate(
                "trial",
                Some(Claim {
                    project: "atlas",
                    unit: "extra",
                    role: "review",
                    points: 1
                })
            )
            .is_err()
    );
    assert_eq!(reader.simulate("trial", None).unwrap(), report);
    let other = reader.simulate("other", None).unwrap();
    assert_eq!(other["balances"]["codex"]["used"], 0);
    assert_eq!(other["projects"], serde_json::json!({}));
}

const SAVE: [&str; 6] = [
    "checkpoint",
    "atlas",
    "index",
    "base-1",
    "unit-tests",
    "integration",
];
const RESUME: [&str; 6] = ["resume", "atlas", "index", "base-1", "finish", "20"];

#[test]
fn concurrent_resumes_share_one_checkpoint_and_charge_once() {
    let ws = Workspace::new("resume");
    ws.activate_example();
    ws.simulate(&["claim", "atlas", "index", "implementation", "90"]);
    let saved = ws.simulate(&SAVE);
    assert_eq!(saved["created"], true);
    assert_eq!(ws.simulate(&SAVE)["created"], false);
    let workers: Vec<_> = (0..5)
        .map(|_| {
            ws.simulation(&RESUME)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut wins = 0;
    for worker in workers {
        let result = worker.wait_with_output().unwrap();
        assert!(result.status.success());
        let reply: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(reply["checkpoint"], saved["checkpoint"]);
        assert_eq!(reply["source_provider"], "antigravity");
        assert_eq!(reply["decision"]["provider"], "codex");
        match reply["decision"]["state"].as_str() {
            Some("claimed") => wins += 1,
            Some("replay") => {}
            _ => panic!("unexpected decision"),
        }
    }
    assert_eq!(wins, 1);
    let status = ws.simulate(&["status"]);
    assert_eq!(
        status["projects"]["atlas"],
        serde_json::json!({"antigravity":90,"codex":20})
    );
    assert_eq!(status["recent"][0]["resumed_from"], "index");
    assert!(!status.to_string().contains("unit-tests"));
    for (i, value) in [(4, "other"), (5, "19")] {
        let mut changed = RESUME;
        changed[i] = value;
        assert!(!ws.simulation(&changed).output().unwrap().status.success());
    }
    assert_eq!(ws.simulate(&["status"]), status);
}

#[test]
fn handoff_rejects_conflicts_and_changed_policy_without_spend() {
    let ws = Workspace::new("conflicts");
    ws.activate_example();
    assert!(!ws.simulation(&SAVE).output().unwrap().status.success());
    ws.simulate(&["claim", "atlas", "index", "implementation", "10"]);
    ws.simulate(&["claim", "atlas", "busy", "implementation", "20"]);
    ws.simulate(&SAVE);
    let initial = ws.simulate(&["status"]);
    for (mut args, i, value) in [
        (SAVE, 5, "revised"),
        (RESUME, 3, "base-2"),
        (RESUME, 4, "busy"),
        (RESUME, 1, "other"),
    ] {
        args[i] = value;
        assert!(!ws.simulation(&args).output().unwrap().status.success());
    }
    assert_eq!(ws.simulate(&["status"]), initial);
    ws.activate_example();
    assert!(!ws.simulation(&RESUME).output().unwrap().status.success());
    assert_eq!(ws.simulate(&["status"])["balances"], initial["balances"]);
}

#[test]
fn blocked_resume_keeps_checkpoint_and_never_returns_to_source() {
    let ws = Workspace::new("blocked-resume");
    ws.activate_example();
    ws.simulate(&["claim", "atlas", "index", "implementation", "10"]);
    ws.simulate(&["claim", "relay", "review", "review", "70"]);
    ws.simulate(&SAVE);
    let before = ws.simulate(&["status"]);
    let blocked = ws.simulate(&RESUME);
    assert_eq!(blocked["decision"]["state"], "blocked");
    assert_eq!(blocked["decision"]["skipped"][0]["available"], 10);
    assert_eq!(ws.simulate(&["status"]), before);
    let mut smaller = RESUME;
    smaller[5] = "10";
    assert_eq!(ws.simulate(&smaller)["decision"]["provider"], "codex");
    ws.simulate(&[
        "checkpoint",
        "atlas",
        "finish",
        "base-2",
        "integration",
        "delivery",
    ]);
    let result = ws.simulate(&["resume", "atlas", "finish", "base-2", "third", "1"]);
    assert_eq!(result["decision"]["state"], "blocked");
}
