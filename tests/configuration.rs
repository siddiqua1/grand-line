use grand_line::config::History;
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

fn assert_single_resume(
    ws: &Workspace,
    request: &[&str],
    checkpoint: &Value,
    expected_provider: &str,
) {
    let workers: Vec<_> = (0..5)
        .map(|_| {
            ws.simulation(request)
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
        assert_eq!(&reply["checkpoint"], checkpoint);
        assert_eq!(reply["source_provider"], "antigravity");
        assert_eq!(reply["decision"]["provider"], expected_provider);
        match reply["decision"]["state"].as_str() {
            Some("claimed") => wins += 1,
            Some("replay") => {}
            _ => panic!("unexpected decision"),
        }
    }
    assert_eq!(wins, 1);
}

#[test]
fn concurrent_resumes_share_one_checkpoint_and_charge_once() {
    let ws = Workspace::new("resume");
    ws.activate_example();
    ws.simulate(&["claim", "atlas", "index", "implementation", "90"]);
    let saved = ws.simulate(&SAVE);
    assert_eq!(saved["created"], true);
    assert_eq!(ws.simulate(&SAVE)["created"], false);
    assert_single_resume(&ws, &RESUME, &saved["checkpoint"], "codex");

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
    let report = ws.simulate(&["status"]);
    assert_eq!(report["balances"], before["balances"]);
    assert_eq!(
        report["pending_handoffs"][0]["capacity_block"],
        serde_json::json!({
            "requested":20,"routes":[{"provider":"codex","available":10,"shortfall":10,"retry_min":1}]
        })
    );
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
    assert_eq!(
        ws.simulate(&["status"])["pending_handoffs"][0]["capacity_block"],
        serde_json::json!({"requested":1,"routes":[]})
    );
}

const PASS: &str = r#"{"scenario":"trial","project":"atlas","unit":"index","contract":1,"gate":"all-checks-v1","checks":[{"name":"unit","passed":true}]}"#;
const SAVE_GIT: [&str; 5] = ["checkpoint-git", "atlas", "index", "fixture", "integration"];
const RESUME_GIT: [&str; 6] = ["resume-git", "atlas", "index", "fixture", "finish", "20"];

impl Workspace {
    fn git(&self, args: &[&str]) {
        let mut command = Command::new("git");
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("GIT_") {
                command.env_remove(key);
            }
        }
        let output = command
            .current_dir(self.0.join("fixture"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .args([
                "-c",
                "user.name=Grand Line Fixture",
                "-c",
                "user.email=fixture@users.noreply.github.com",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "Fixture Git command failed: {args:?}"
        );
    }

    fn fixture(case: &str) -> Self {
        let ws = Self::unapproved_fixture(case);
        ws.simulate(&["approve-contract", "atlas", "index", "0", "unit"]);
        ws
    }

    fn unapproved_fixture(case: &str) -> Self {
        let ws = Self::new(case);
        ws.activate_example();
        ws.simulate(&["claim", "atlas", "index", "implementation", "90"]);
        ws.init_fixture();
        ws
    }

    fn init_fixture(&self) {
        fs::create_dir(self.0.join("fixture")).unwrap();
        self.git(&["init", "--template="]);
        self.write_evidence(PASS);
        self.git(&["add", "grand-line-evidence.json"]);
        self.git(&["commit", "-m", "Record synthetic passing evidence"]);
    }

    fn write_evidence(&self, record: &str) {
        fs::write(self.0.join("fixture/grand-line-evidence.json"), record).unwrap();
    }
}

#[test]
fn git_checkpoint_rechecks_head_index_and_bytes_before_charging() {
    let ws = Workspace::fixture("recheck");
    let saved = ws.simulate(&SAVE_GIT);
    assert_eq!(saved["verified"], serde_json::json!([]));
    let base = saved["checkpoint"]["base"].as_str().unwrap();
    assert!(base.starts_with("git:"));
    let original = ws.simulate(&["status"]);
    assert_eq!(
        original["pending_handoffs"],
        serde_json::json!([{"project":"atlas","unit":"index","revision":1,"git":true,"contract":1,"needs_evidence":false,"inspection_failed":false,"capacity_block":null,"reassessed":null,"policy_preview":null,"verification":{"local":0,"reported":1}}])
    );
    assert!(!original.to_string().contains(base));
    let mut bypass = RESUME;
    bypass[3] = base;
    assert!(!ws.simulation(&bypass).output().unwrap().status.success());

    ws.write_evidence(&format!("{PASS}\n"));
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    ws.git(&["add", "grand-line-evidence.json"]);
    ws.write_evidence(PASS);
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_inspection_failed(&ws, original);

    ws.git(&["restore", "--staged", "grand-line-evidence.json"]);
    let reply = ws.simulate(&RESUME_GIT);
    assert_eq!(reply["checkpoint"], saved["checkpoint"]);
    assert_eq!(reply["decision"]["state"], "claimed");
    assert_eq!(ws.simulate(&RESUME_GIT)["decision"]["state"], "replay");
    assert_eq!(
        ws.simulate(&["status"])["pending_handoffs"],
        serde_json::json!([])
    );
    assert_eq!(ws.simulate(&["status"])["projects"]["atlas"]["codex"], 20);
}

#[test]
fn unchanged_artifact_on_different_commit_is_stale() {
    let ws = Workspace::fixture("different-head");
    ws.simulate(&SAVE_GIT);
    let original = ws.simulate(&["status"]);
    ws.git(&["commit", "--allow-empty", "-m", "Advance fixture HEAD"]);
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_inspection_failed(&ws, original);
}

#[test]
fn committed_record_must_pass_and_match_the_claim() {
    let ws = Workspace::fixture("invalid-record");
    for record in [
        PASS.replace("true", "false"),
        PASS.replace("trial", "other"),
        PASS.replacen("{", r#"{"verified":["builtin.config-v1"],"#, 1),
        PASS.replace("all-checks-v1", "other"),
        PASS.replace("]}", r#",{"name":"unit","passed":true}]}"#),
        PASS.replace("atlas", "other"),
        PASS.replace("index", "other"),
        "private-marker".into(),
        "x".repeat(4097),
    ] {
        ws.write_evidence(&record);
        ws.git(&["add", "grand-line-evidence.json"]);
        ws.git(&["commit", "-m", "Install rejected fixture"]);
        let rejected = ws.simulation(&SAVE_GIT).output().unwrap();
        assert!(!rejected.status.success());
        assert!(!String::from_utf8_lossy(&rejected.stderr).contains("private-marker"));
    }
}

#[test]
fn git_checkpoint_contract_change_blocks_unchanged_head_until_fresh_evidence() {
    let ws = Workspace::fixture("contract-update");
    assert!(!ws.simulation(&SAVE).output().unwrap().status.success());
    ws.simulate(&SAVE_GIT);
    let before = ws.simulate(&["status"]);
    let update = [
        "approve-contract",
        "atlas",
        "index",
        "1",
        "unit",
        "integration",
    ];
    assert_eq!(ws.simulate(&update)["contract"], 2);
    for args in [&update[..], &RESUME_GIT, &SAVE_GIT] {
        assert!(!ws.simulation(args).output().unwrap().status.success());
    }
    let blocked = ws.simulate(&["status"]);
    assert_eq!(blocked["balances"], before["balances"]);
    assert_eq!(blocked["pending_handoffs"][0]["needs_evidence"], true);
    assert!(blocked["pending_handoffs"][0]["verification"].is_null());
    let partial = PASS.replace("contract\":1", "contract\":2");
    ws.write_evidence(&partial);
    ws.git(&["add", "grand-line-evidence.json"]);
    ws.git(&["commit", "-m", "Missing integration"]);
    assert!(!ws.simulation(&SAVE_GIT).output().unwrap().status.success());
    ws.write_evidence(&partial.replace("]}", r#",{"name":"integration","passed":true}]}"#));
    ws.git(&["add", "grand-line-evidence.json"]);
    ws.git(&["commit", "-m", "Both checks"]);
    ws.simulate(&SAVE_GIT);
    let updated = ws.simulate(&["status"]);
    assert_eq!(updated["pending_handoffs"][0]["needs_evidence"], false);
    assert_eq!(
        updated["pending_handoffs"][0]["verification"],
        serde_json::json!({"local":0,"reported":2})
    );
    ws.simulate(&RESUME_GIT);
    assert_eq!(ws.simulate(&RESUME_GIT)["decision"]["state"], "replay");
    assert!(
        !ws.simulation(&["approve-contract", "atlas", "index", "2", "unit"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn git_checkpoint_requires_separate_explicit_approval() {
    let ws = Workspace::unapproved_fixture("unapproved");
    for args in [
        &["approve-contract", "atlas", "index", "0"][..],
        &["approve-contract", "atlas", "index", "0", "unit", "unit"],
        &["approve-contract", "atlas", "index", "0", "invalid/name"],
        &SAVE_GIT,
    ] {
        assert!(!ws.simulation(args).output().unwrap().status.success());
    }
    assert_eq!(
        ws.simulate(&["status"])["pending_handoffs"],
        serde_json::json!([])
    );
    ws.simulate(&["approve-contract", "atlas", "index", "0", "unit"]);
    ws.simulate(&SAVE_GIT);
}

#[test]
fn git_checkpoint_recomputes_builtin_config_before_save_and_resume() {
    let ws = Workspace::unapproved_fixture("builtin");
    let mut approval = [
        "approve-contract",
        "atlas",
        "index",
        "0",
        "builtin.config-v2",
        "unit",
    ];
    assert!(!ws.simulation(&approval).output().unwrap().status.success());
    approval[4] = "builtin.config-v1";
    ws.simulate(&approval);
    ws.write_evidence(&PASS.replace("]}", r#",{"name":"builtin.config-v1","passed":true}]}"#));
    ws.git(&["add", "grand-line-evidence.json"]);
    ws.git(&["commit", "-m", "Claim configuration passed"]);
    assert!(!ws.simulation(&SAVE_GIT).output().unwrap().status.success());

    let file = ws.0.join("fixture/grand-line.toml");
    let valid = include_str!("../grand-line.toml");
    for invalid in [
        "private-marker".to_owned(),
        valid.replace("codex = 20", "codex = 101"),
        format!("{valid}\n#{}", "a".repeat(65536)),
    ] {
        fs::write(&file, invalid).unwrap();
        ws.git(&["add", "grand-line.toml"]);
        ws.git(&["commit", "-m", "Invalid configuration"]);
        let rejected = ws.simulation(&SAVE_GIT).output().unwrap();
        assert!(!rejected.status.success());
        assert!(!String::from_utf8_lossy(&rejected.stderr).contains("private-marker"));
    }
    fs::write(&file, valid).unwrap();
    ws.git(&["add", "grand-line.toml"]);
    ws.git(&["commit", "-m", "Valid configuration"]);
    let saved = ws.simulate(&SAVE_GIT);
    assert_eq!(saved["verified"], serde_json::json!(["builtin.config-v1"]));
    let before = ws.simulate(&["status"]);
    assert_eq!(
        before["pending_handoffs"][0]["verification"],
        serde_json::json!({"local":1,"reported":1})
    );
    assert!(!before.to_string().contains("builtin.config-v1"));
    fs::write(&file, valid.replace("fleet", "focus")).unwrap();
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    ws.git(&["add", "grand-line.toml"]);
    fs::write(&file, valid).unwrap();
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_inspection_failed(&ws, before);
    ws.git(&["restore", "--staged", "grand-line.toml"]);
    ws.simulate(&RESUME_GIT);
    assert_eq!(ws.simulate(&RESUME_GIT)["decision"]["state"], "replay");
}

#[test]
fn legacy_checkpoint_needs_reinspection_to_show_verification_counts() {
    let ws = Workspace::fixture("legacy-checkpoint");
    ws.simulate(&SAVE_GIT);
    let original = ws.simulate(&["status"]);
    rusqlite::Connection::open(ws.0.join("grand-line-settings.sqlite"))
        .unwrap()
        .execute("DROP TABLE simulated_verification", [])
        .unwrap();
    let legacy = ws.simulate(&["status"]);
    let mut reader =
        grand_line::config::Settings::read_only(&ws.0.join("grand-line-settings.sqlite")).unwrap();
    assert_eq!(reader.simulate("trial", None).unwrap(), legacy);
    assert!(legacy["pending_handoffs"][0]["verification"].is_null());
    assert_eq!(legacy["pending_handoffs"][0]["needs_evidence"], false);
    ws.write_evidence("invalid");
    assert!(!ws.simulation(&SAVE_GIT).output().unwrap().status.success());
    assert_eq!(ws.simulate(&["status"]), legacy);
    ws.write_evidence(PASS);
    assert_eq!(ws.simulate(&SAVE_GIT)["created"], false);
    assert_eq!(reader.simulate("trial", None).unwrap(), original);
    assert_eq!(
        reader.simulate("other", None).unwrap()["pending_handoffs"],
        serde_json::json!([])
    );
}

fn assert_inspection_failed(ws: &Workspace, mut prior: Value) {
    prior["pending_handoffs"][0]["inspection_failed"] = Value::Bool(true);
    assert_eq!(ws.simulate(&["status"]), prior);
}

#[test]
fn failed_git_inspection_is_scoped_and_clears_on_recheck() {
    let ws = Workspace::fixture("inspection-warning");
    ws.simulate(&SAVE_GIT);
    let original = ws.simulate(&["status"]);
    let mut missing = RESUME_GIT;
    missing[3] = "private-path-marker";
    for _ in 0..2 {
        assert!(!ws.simulation(&missing).output().unwrap().status.success());
        assert_inspection_failed(&ws, original.clone());
    }
    assert!(
        !fs::read(ws.0.join("grand-line-settings.sqlite"))
            .unwrap()
            .windows(missing[3].len())
            .any(|part| part == missing[3].as_bytes())
    );
    ws.simulate(&SAVE_GIT);
    assert_eq!(ws.simulate(&["status"]), original);
    assert!(!ws.simulation(&missing).output().unwrap().status.success());
    let mut expensive = RESUME_GIT;
    expensive[5] = "90";
    assert_eq!(ws.simulate(&expensive)["decision"]["state"], "blocked");
    let checked = ws.simulate(&["status"]);
    assert_eq!(checked["pending_handoffs"][0]["inspection_failed"], false);
    assert_eq!(
        checked["pending_handoffs"][0]["capacity_block"]["requested"],
        90
    );
    assert_eq!(checked["balances"], original["balances"]);
    assert!(!ws.simulation(&missing).output().unwrap().status.success());
    ws.simulate(&["approve-contract", "atlas", "index", "1", "unit"]);
    let pending = ws.simulate(&["status"]);
    assert!(pending["pending_handoffs"][0]["capacity_block"].is_null());
    assert_eq!(pending["pending_handoffs"][0]["inspection_failed"], false);
    assert_eq!(pending["pending_handoffs"][0]["needs_evidence"], true);
}

#[test]
fn blocked_handoff_tracks_shared_usage_and_latest_request_until_policy_changes() {
    let ws = Workspace::fixture("shared-pressure");
    ws.simulate(&SAVE_GIT);
    let mut request = RESUME_GIT;
    request[5] = "100";
    ws.simulate(&request);
    let mut reader =
        grand_line::config::Settings::read_only(&ws.0.join("grand-line-settings.sqlite")).unwrap();
    let report = reader.simulate("trial", None).unwrap();
    assert_eq!(
        report["pending_handoffs"][0]["capacity_block"]["routes"][0]["shortfall"],
        20
    );
    ws.simulate(&["claim", "other", "check", "review", "15"]);
    request[5] = "90";
    ws.simulate(&request);
    let report = reader.simulate("trial", None).unwrap();
    assert_eq!(
        report["pending_handoffs"][0]["capacity_block"],
        serde_json::json!({
            "requested":90,"routes":[{"provider":"codex","available":65,"shortfall":25,"retry_min":1}]
        })
    );
    ws.simulate(&["claim", "other", "more", "review", "10"]);
    let report = reader.simulate("trial", None).unwrap();
    assert_eq!(
        report["pending_handoffs"][0]["capacity_block"]["routes"][0]["shortfall"],
        35
    );
    let ticket = ws.stage("focus");
    ws.config(&["activate", &ticket]);
    let report = reader.simulate("trial", None).unwrap();
    assert!(report["pending_handoffs"][0]["capacity_block"].is_null());
}

#[test]
fn concurrent_git_retries_follow_the_first_eligible_range_and_charge_once() {
    let ws = Workspace::new("multi-route");
    fs::write(
        ws.0.join("routes.toml"),
        r#"
layout = "fleet"
[profiles]
implementation = "antigravity"
review = "codex"
[fallbacks]
implementation = ["codex", "opencode", "pi", "claude"]
[provider_reserves]
codex = 90
opencode = 60
pi = 70
claude = 50
"#,
    )
    .unwrap();
    let staged = ws.config(&["stage", "routes.toml"]);
    ws.config(&["activate", staged["ticket"].as_str().unwrap()]);
    ws.simulate(&["claim", "atlas", "index", "implementation", "90"]);
    ws.init_fixture();
    ws.simulate(&["approve-contract", "atlas", "index", "0", "unit"]);
    let saved = ws.simulate(&SAVE_GIT);
    let mut request = RESUME_GIT;
    request[5] = "60";
    assert_eq!(ws.simulate(&request)["decision"]["state"], "blocked");
    let report = ws.simulate(&["status"]);
    assert_eq!(
        report["pending_handoffs"][0]["capacity_block"]["routes"],
        serde_json::json!([
            {"provider":"codex","available":10,"shortfall":50,"retry_min":1},
            {"provider":"opencode","available":40,"shortfall":20,"retry_min":11},
            {"provider":"pi","available":30,"shortfall":30,"retry_min":null},
            {"provider":"claude","available":50,"shortfall":10,"retry_min":41}
        ])
    );
    let changed = ws.simulate(&["claim", "relay", "review", "review", "10"]);
    let routes = &changed["pending_handoffs"][0]["capacity_block"]["routes"];
    assert_eq!(routes[0]["retry_min"], Value::Null);
    assert_eq!(routes[1]["retry_min"], 1);

    request[5] = "40";
    assert_single_resume(&ws, &request, &saved["checkpoint"], "opencode");
    let after = ws.simulate(&["status"]);
    assert_eq!(
        after["projects"]["atlas"],
        serde_json::json!({"antigravity":90,"opencode":40})
    );
    assert_eq!(after["pending_handoffs"], serde_json::json!([]));
    assert_eq!(after["balances"]["opencode"]["available"], 0);
}

#[test]
fn competing_handoffs_share_the_last_points_and_preserve_routing_history() {
    for (case, extra) in [("next-route", true), ("no-route", false)] {
        let ws = Workspace::new(case);
        let mut policy = include_str!("../grand-line.toml").replace("codex = 20", "codex = 80");
        if extra {
            policy = policy.replace("[\"codex\"]", "[\"codex\", \"opencode\"]");
        }
        fs::write(ws.0.join("routes.toml"), policy).unwrap();
        let staged = ws.config(&["stage", "routes.toml"]);
        ws.config(&["activate", staged["ticket"].as_str().unwrap()]);
        let projects = ["atlas", "relay"];
        for project in projects {
            ws.simulate(&["claim", project, "index", "implementation", "45"]);
            let mut save = SAVE;
            save[1] = project;
            ws.simulate(&save);
        }
        let workers = projects.map(|project| {
            let mut request = RESUME;
            request[1] = project;
            let child = ws
                .simulation(&request)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            (request, child)
        });
        let mut winners = 0;
        for (request, child) in workers {
            let output = child.wait_with_output().unwrap();
            assert!(output.status.success());
            let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
            let decision = &reply["decision"];
            if decision["provider"] == "codex" {
                winners += 1;
                assert_eq!(decision["skipped"], serde_json::json!([]));
            } else {
                assert_eq!(
                    decision["skipped"],
                    serde_json::json!([{"provider":"codex","available":0,"reserved":80}])
                );
                if extra {
                    assert_eq!(decision["provider"], "opencode");
                } else {
                    assert_eq!(decision["state"], "blocked");
                    continue;
                }
            }
            let replay = ws.simulate(&request);
            assert_eq!(replay["decision"]["state"], "replay");
            assert_eq!(replay["decision"]["skipped"], decision["skipped"]);
        }
        assert_eq!(winners, 1);
        let report = ws.simulate(&["status"]);
        assert_eq!(report["balances"]["codex"]["used"], 20);
        assert_eq!(report["balances"]["antigravity"]["used"], 90);
        if extra {
            assert_eq!(report["balances"]["opencode"]["used"], 20);
            assert_eq!(report["pending_handoffs"], serde_json::json!([]));
            assert_eq!(report["recent"][0]["skipped"][0]["reserved"], 80);
            let ticket = ws.stage("focus");
            ws.config(&["activate", &ticket]);
            assert_eq!(ws.simulate(&["status"])["recent"], report["recent"]);
        } else {
            assert_eq!(report["pending_handoffs"].as_array().unwrap().len(), 1);
            assert_eq!(
                report["pending_handoffs"][0]["capacity_block"]["routes"][0]["shortfall"],
                20
            );
        }
    }
}

#[test]
fn legacy_fallback_replays_without_inventing_a_reason() {
    let ws = Workspace::new("legacy-fallback");
    ws.activate_example();
    ws.simulate(&["claim", "atlas", "one", "implementation", "90"]);
    let request = ["claim", "relay", "two", "implementation", "20"];
    let saved = ws.simulate(&request);
    assert_eq!(saved["recent"][0]["skipped"], saved["decision"]["skipped"]);
    assert_eq!(saved["recent"][0]["skipped"][0]["reserved"], 10);
    rusqlite::Connection::open(ws.0.join("grand-line-settings.sqlite"))
        .unwrap()
        .execute("DROP TABLE simulated_fallback", [])
        .unwrap();
    let replay = ws.simulate(&request);
    assert_eq!(replay["decision"]["state"], "replay");
    assert_eq!(replay["decision"]["provider"], "codex");
    assert_eq!(replay["balances"], saved["balances"]);
    assert!(replay["decision"]["skipped"].is_null());
    assert!(replay["recent"][0]["skipped"].is_null());
}

#[test]
fn reassessment_pins_policy_and_rechecks_git_without_repricing_the_claim() {
    let ws = Workspace::fixture("reassess-git");
    ws.simulate(&SAVE_GIT);
    let approve = ["reassess-git", "atlas", "index", "fixture", "1", "2"];
    assert!(!ws.simulation(&approve).output().unwrap().status.success());
    let source =
        include_str!("../grand-line.toml").replace("[\"codex\"]", "[\"opencode\", \"codex\"]");
    fs::write(ws.0.join("routes.toml"), source).unwrap();
    let staged = ws.config(&["stage", "routes.toml"]);
    ws.config(&["activate", staged["ticket"].as_str().unwrap()]);
    let start = ws.simulate(&["status"]);
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    let mut stale = approve;
    stale[4] = "2";
    assert!(!ws.simulation(&stale).output().unwrap().status.success());
    ws.write_evidence("invalid");
    assert!(!ws.simulation(&approve).output().unwrap().status.success());
    ws.write_evidence(PASS);
    let approved = ws.simulate(&approve);
    assert_eq!(approved["routes"], serde_json::json!(["opencode", "codex"]));
    assert_eq!(ws.simulate(&approve), approved);
    let ready = ws.simulate(&["status"]);
    assert_eq!(ready["balances"], start["balances"]);
    assert_eq!(ready["pending_handoffs"][0]["revision"], 1);
    assert_eq!(ready["pending_handoffs"][0]["reassessed"], 2);
    assert!(ready["pending_handoffs"][0]["policy_preview"].is_null());
    ws.write_evidence("invalid");
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    ws.write_evidence(PASS);
    let result = ws.simulate(&RESUME_GIT);
    assert_eq!(result["decision"]["provider"], "opencode");
    assert_eq!(result["decision"]["revision"], 2);
    assert_eq!(ws.simulate(&["status"])["recent"][1]["revision"], 1);
    assert!(!ws.simulation(&approve).output().unwrap().status.success());
    ws.activate_example();
    assert_eq!(ws.simulate(&RESUME_GIT)["decision"]["state"], "replay");
}

#[test]
fn reassessment_expires_on_policy_or_contract_change() {
    let ws = Workspace::fixture("reassess-expiry");
    ws.simulate(&SAVE_GIT);
    ws.activate_example();
    let mut approve = ["reassess-git", "atlas", "index", "fixture", "1", "2"];
    ws.simulate(&approve);
    ws.activate_example();
    assert!(!ws.simulation(&approve).output().unwrap().status.success());
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    approve[5] = "3";
    ws.simulate(&approve);
    ws.simulate(&["approve-contract", "atlas", "index", "1", "unit"]);
    ws.write_evidence(&PASS.replace("contract\":1", "contract\":2"));
    ws.git(&["add", "grand-line-evidence.json"]);
    ws.git(&["commit", "-m", "Refresh contract"]);
    ws.simulate(&SAVE_GIT);
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    approve[4] = "2";
    ws.simulate(&approve);
    assert_eq!(ws.simulate(&RESUME_GIT)["decision"]["revision"], 3);
}

#[test]
fn label_reassessment_requires_a_later_route_and_preserves_new_shortfalls() {
    let ws = Workspace::new("label-reassess");
    ws.activate_example();
    ws.simulate(&["claim", "atlas", "index", "implementation", "90"]);
    ws.simulate(&SAVE);
    let mut expensive = RESUME;
    expensive[5] = "95";
    ws.simulate(&expensive);
    let no_fallback = include_str!("../grand-line.toml").replace("[\"codex\"]", "[]");
    fs::write(ws.0.join("single.toml"), no_fallback).unwrap();
    let staged = ws.config(&["stage", "single.toml"]);
    ws.config(&["activate", staged["ticket"].as_str().unwrap()]);
    let mut approve = ["reassess", "atlas", "index", "base-1", "2"];
    assert!(!ws.simulation(&approve).output().unwrap().status.success());
    ws.activate_example();
    approve[4] = "3";
    ws.simulate(&approve);
    assert!(ws.simulate(&["status"])["pending_handoffs"][0]["capacity_block"].is_null());
    ws.simulate(&expensive);
    ws.simulate(&approve);
    let report = ws.simulate(&["status"]);
    assert_eq!(
        report["pending_handoffs"][0]["capacity_block"]["routes"][0]["shortfall"],
        15
    );
    assert_eq!(ws.simulate(&RESUME)["decision"]["revision"], 3);
}

#[test]
fn reassessment_preview_is_read_only_and_tracks_reserves_and_missing_routes() {
    let ws = Workspace::fixture("route-preview");
    ws.simulate(&SAVE_GIT);
    let mut reader =
        grand_line::config::Settings::read_only(&ws.0.join("grand-line-settings.sqlite")).unwrap();
    let preview = |reader: &mut grand_line::config::Settings| {
        reader.simulate("trial", None).unwrap()["pending_handoffs"][0]["policy_preview"].clone()
    };
    assert_eq!(preview(&mut reader), Value::Null);
    let activate = |policy: &str| {
        fs::write(ws.0.join("routes.toml"), policy).unwrap();
        let staged = ws.config(&["stage", "routes.toml"]);
        ws.config(&["activate", staged["ticket"].as_str().unwrap()]);
    };
    let policy = include_str!("../grand-line.toml");
    activate(&policy.replace("[\"codex\"]", "[\"opencode\",\"codex\"]"));
    let first = preview(&mut reader);
    assert_eq!(
        first,
        serde_json::json!({
            "policy":2,"source":"antigravity","role":"implementation","blocker":null,
            "routes":[{"provider":"opencode","available":100,"reserved":0},
                      {"provider":"codex","available":80,"reserved":20}]
        })
    );
    assert_eq!(preview(&mut reader), first);
    assert!(
        !ws.simulation(&RESUME_GIT)
            .output()
            .unwrap()
            .status
            .success()
    );
    ws.simulate(&["claim", "relay", "review", "review", "80"]);
    let depleted = preview(&mut reader);
    assert_eq!(depleted["routes"][1]["available"], 0);
    assert_eq!(depleted["routes"][1]["reserved"], 20);
    activate(&policy.replace(
        "implementation = \"antigravity\"",
        "implementation = \"pi\"",
    ));
    let absent = preview(&mut reader);
    assert_eq!(absent["routes"], serde_json::json!([]));
    assert_eq!(
        absent["blocker"],
        "Source route is absent from the approved policy"
    );
    assert!(
        !ws.simulation(&["reassess-git", "atlas", "index", "fixture", "1", "3"])
            .output()
            .unwrap()
            .status
            .success()
    );
    activate(&policy.replace("[\"codex\"]", "[]"));
    assert_eq!(
        preview(&mut reader)["blocker"],
        "No later provider in the active policy"
    );
    activate("layout = 'fleet'\n[profiles]\nreview = 'codex'\n[provider_reserves]\n");
    assert_eq!(
        preview(&mut reader)["blocker"],
        "Role has no active profile"
    );
}

#[cfg(unix)]
impl Workspace {
    fn doctor(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_grand-line"))
            .current_dir(&self.0)
            .env("PATH", &self.0)
            .arg("doctor")
            .args(args)
            .output()
            .unwrap()
    }
}

#[cfg(unix)]
#[test]
fn doctor_cache_is_explicit_sanitized_and_expires_without_rerunning_tools() {
    use std::os::unix::fs::PermissionsExt;
    let ws = Workspace::new("doctor-cache");
    ws.activate_example();
    for (name, code) in [("git", 0), ("agy", 0), ("codex", 1)] {
        let path = ws.0.join(name);
        fs::write(&path,format!("#!/bin/sh\n[ \"$1\" = --version ] || exit 2\necho private-probe-marker\necho x >> calls\nexit {code}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    assert!(ws.doctor(&[]).status.success());
    let before = ws.simulate(&["status"]);
    assert_eq!(before["probes"]["codex"]["state"], "unknown");
    let output = ws.doctor(&["--save"]);
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("private-probe-marker"));
    let path = ws.0.join("grand-line-settings.sqlite");
    let mut reader = grand_line::config::Settings::read_only(&path).unwrap();
    let report = reader.simulate("trial", None).unwrap();
    assert_eq!(report["probes"]["git"]["state"], "passed");
    assert_eq!(report["probes"]["antigravity"]["state"], "passed");
    assert_eq!(report["probes"]["codex"]["state"], "failed");
    assert_eq!(report["probes"]["opencode"]["state"], "unavailable");
    assert_eq!(report["balances"], before["balances"]);
    assert!(
        !fs::read(&path)
            .unwrap()
            .windows(b"private-probe-marker".len())
            .any(|w| w == b"private-probe-marker")
    );
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute(
        "UPDATE cli_probe SET checked_at=unixepoch()-901 WHERE provider='antigravity'",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE cli_probe SET checked_at=unixepoch()+3600 WHERE provider='codex'",
        [],
    )
    .unwrap();
    let stale = reader.simulate("trial", None).unwrap();
    for provider in ["antigravity", "codex"] {
        assert_eq!(stale["probes"][provider]["state"], "stale");
    }
    assert_eq!(
        fs::read_to_string(ws.0.join("calls"))
            .unwrap()
            .lines()
            .count(),
        6
    );
}

#[cfg(unix)]
#[test]
fn targeted_probe_refresh_preserves_other_checks_and_does_not_gate_simulated_routes() {
    use std::os::unix::fs::PermissionsExt;
    let ws = Workspace::new("targeted-probe");
    ws.activate_example();
    ws.simulate(&["claim", "atlas", "index", "implementation", "90"]);
    ws.simulate(&SAVE);
    ws.activate_example();
    for (name, code) in [("agy", 0), ("codex", 1), ("unlisted", 0)] {
        let file = ws.0.join(name);
        fs::write(
            &file,
            format!(
                "#!/bin/sh\n[ \"$1\" = --version ] || exit 2\necho {name} >> calls\nexit {code}\n"
            ),
        )
        .unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let before = ws.simulate(&["status"]);
    for target in ["unlisted", "./codex", "--anything"] {
        assert!(!ws.doctor(&["--save", target]).status.success());
    }
    assert!(!ws.0.join("calls").exists());
    assert!(ws.doctor(&["antigravity"]).status.success());
    assert_eq!(ws.simulate(&["status"]), before);
    assert!(ws.doctor(&["--save", "agy"]).status.success());
    let first = ws.simulate(&["status"]);
    assert_eq!(first["probes"]["antigravity"]["state"], "passed");
    assert_eq!(first["probes"]["codex"]["state"], "unknown");
    assert!(ws.doctor(&["--save", "codex"]).status.success());
    let report = ws.simulate(&["status"]);
    assert_eq!(
        report["probes"]["antigravity"],
        first["probes"]["antigravity"]
    );
    assert_eq!(report["probes"]["codex"]["state"], "failed");
    assert_eq!(report["pending_handoffs"], before["pending_handoffs"]);
    assert_eq!(report["balances"], before["balances"]);
    ws.simulate(&["reassess", "atlas", "index", "base-1", "2"]);
    assert_eq!(ws.simulate(&RESUME)["decision"]["provider"], "codex");
    assert_eq!(
        fs::read_to_string(ws.0.join("calls")).unwrap(),
        "agy\nagy\ncodex\n"
    );
}

#[test]
fn host_snapshot_is_aggregate_only_and_leaves_workspace_empty() {
    let ws = Workspace::new("host");
    let output = Command::new(env!("CARGO_BIN_EXE_grand-line"))
        .current_dir(&ws.0)
        .arg("host")
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let fields = report.as_object().unwrap();
    assert_eq!(fields.len(), 7);
    for key in [
        "cpu_percent",
        "memory_available_bytes",
        "disk_available_bytes",
        "process_rss_bytes",
        "process_peak_rss_bytes",
        "process_write_bytes_since_baseline",
        "process_write_bytes_per_second",
    ] {
        assert!(fields[key].is_null() || fields[key].is_u64());
    }
    assert!(fields["cpu_percent"].as_u64().is_none_or(|cpu| cpu <= 100));
    assert!(fs::read_dir(&ws.0).unwrap().next().is_none());
}

#[test]
fn walkthrough_decisions_survive_restart_and_reject_competing_answers() {
    use grand_line::config::Walkthrough;
    let ws = Workspace::new("walkthrough");
    let path = ws.0.join("walkthrough.sqlite");
    let mut first = Walkthrough::open(&path).unwrap();
    let workspace = first.snapshot().unwrap()["workspace"].clone();
    let act = |project: &str, revision: i64, command: Value| {
        serde_json::from_value(serde_json::json!({
            "workspace":workspace,"project":project,"revision":revision,"command":command
        }))
        .unwrap()
    };
    let mut second = Walkthrough::open(&path).unwrap();
    let before = first.snapshot().unwrap();
    assert_eq!(before["projects"].as_array().unwrap().len(), 3);
    assert_eq!(before["capacity"]["balances"]["antigravity"]["used"], 85);
    assert_eq!(before["capacity"]["balances"]["codex"]["used"], 15);
    assert_eq!(before["capacity"]["recent"][0]["fallback"], true);
    let choose = |i| serde_json::json!({"choose":i});
    assert!(first.act(act("Atlas", 1, choose(2))).is_err());
    let decided = first.act(act("Atlas", 1, choose(0))).unwrap();
    assert_eq!(decided["projects"][0]["choice"], 0);
    assert!(second.act(act("Atlas", 1, choose(1))).is_err());
    assert_eq!(second.snapshot().unwrap(), decided);
    second.act(act("Relay", 1, "pause".into())).unwrap();
    assert!(first.act(act("Relay", 2, choose(1))).is_err());
    first.act(act("Relay", 2, "resume".into())).unwrap();
    let final_state = first.act(act("Relay", 3, choose(1))).unwrap();
    assert_eq!(final_state["activity"].as_array().unwrap().len(), 7);
    drop(first);
    drop(second);
    let mut reopened = Walkthrough::open(&path).unwrap();
    assert_eq!(reopened.snapshot().unwrap(), final_state);
    let revised = reopened.act(act("Atlas", 2, "reopen".into())).unwrap();
    assert!(revised["projects"][0]["choice"].is_null());
    assert_eq!(revised["capacity"], before["capacity"]);
    assert_eq!(revised["projects"][1]["choice"], 1);
    assert!(!ws.0.join("grand-line-settings.sqlite").exists());
}

#[test]
fn walkthrough_checks_are_bound_to_the_answer_and_contract() {
    use grand_line::config::Walkthrough;
    use serde_json::json;
    let ws = Workspace::new("walkthrough-checks");
    let path = ws.0.join("demo.sqlite");
    let mut db = Walkthrough::open(&path).unwrap();
    let workspace = db.snapshot().unwrap()["workspace"].clone();
    let action = |project: &str, revision: i64, command: Value| {
        serde_json::from_value(
            json!({ "workspace":workspace,"project": project, "revision": revision, "command": command }),
        )
        .unwrap()
    };
    for (i, (name, winning)) in [("Atlas", 1), ("Relay", 0), ("Prism", 1)]
        .into_iter()
        .enumerate()
    {
        let failed = db
            .act(action(name, 1, json!({"choose":1-winning})))
            .unwrap();
        let nodes = failed["projects"][i]["workflow"].as_array().unwrap();
        for (n, node) in nodes.iter().enumerate() {
            for dep in node["requires"].as_array().unwrap() {
                assert!(nodes[..n].iter().any(|parent| parent["id"] == *dep));
            }
        }
        let blocker = if name == "Atlas" {
            "check-1"
        } else {
            "check-0"
        };
        assert_eq!(nodes[4]["blockers"], json!([blocker]));
        assert_eq!(nodes[4]["state"], "blocked");
        let result = &failed["projects"][i]["evidence"];
        assert_eq!(result["passed"], false);
        assert_eq!(
            result["checks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|check| check["passed"] == false)
                .count(),
            1
        );
        let reopened = db.act(action(name, 2, json!("reopen"))).unwrap();
        assert!(reopened["projects"][i]["evidence"].is_null());
        assert_eq!(
            reopened["projects"][i]["workflow"][4]["blockers"],
            json!(["check-0", "check-1"])
        );
        let passed = db.act(action(name, 3, json!({"choose":winning}))).unwrap();
        assert_eq!(passed["projects"][i]["evidence"]["passed"], true);
        assert_eq!(passed["projects"][i]["decision_revision"], 4);
        assert_eq!(passed["projects"][i]["workflow"][4]["state"], "passed");
    }
    let paused = db.act(action("Atlas", 4, json!("pause"))).unwrap();
    assert_eq!(paused["projects"][0]["decision_revision"], 4);
    drop(db);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "UPDATE demo_evidence SET contract=0 WHERE project='Atlas';
                        UPDATE demo_evidence SET result='{\"passed\":true}' WHERE project='Relay';",
    )
    .unwrap();
    let mut db = Walkthrough::open(&path).unwrap();
    let report = db.snapshot().unwrap();
    assert!(report["projects"][0]["evidence"].is_null());
    assert!(report["projects"][1]["evidence"].is_null());
    assert!(report["projects"][0]["checked_at"].is_null());
    assert!(report["projects"][1]["checked_at"].is_null());
    assert_eq!(report["projects"][1]["workflow"][2]["state"], "expired");
    assert_eq!(report["projects"][1]["workflow"][4]["state"], "blocked");
    assert_eq!(report["projects"][2]["evidence"]["passed"], true);
    assert!(db.history("Relay", 4, History::All).unwrap()["events"][0]["evidence"].is_null());
    assert!(db.history("Atlas", 4, History::All).unwrap()["events"][0]["evidence"].is_null());
    let history = db.history("Prism", 4, History::All).unwrap();
    assert_eq!(history["events"][0]["evidence"]["passed"], true);
    assert_eq!(history["events"][2]["evidence"]["passed"], false);
}

#[test]
fn reading_one_project_cannot_hide_later_or_unrelated_work() {
    use grand_line::config::Walkthrough;
    use serde_json::json;
    let ws = Workspace::new("walkthrough-seen");
    let path = ws.0.join("demo.sqlite");
    let mut db = Walkthrough::open(&path).unwrap();
    let workspace = db.snapshot().unwrap()["workspace"].clone();
    let action = |revision: i64, command: &str| {
        serde_json::from_value(
            json!({"workspace":workspace,"project":"Atlas","revision":revision,"command":command}),
        )
        .unwrap()
    };
    let seen = db.act(action(1, "seen")).unwrap();
    assert_eq!(seen["projects"][0]["unread"], 0);
    assert_eq!(seen["projects"][1]["unread"], 1);
    assert_eq!(seen, db.act(action(1, "seen")).unwrap());
    for revision in 1..=36 {
        db.act(action(
            revision,
            if revision % 2 == 1 { "pause" } else { "resume" },
        ))
        .unwrap();
    }
    assert!(db.act(action(1, "seen")).is_err());
    drop(db);
    let mut db = Walkthrough::open(&path).unwrap();
    let report = db.snapshot().unwrap();
    assert_eq!(report["activity"].as_array().unwrap().len(), 32);
    assert_eq!(report["projects"][0]["unread"], 36);
    assert_eq!(report["projects"][1]["latest"], "prototype");
    assert!(db.history("Atlas", 38, History::All).is_err());
    assert!(db.history("Atlas", 0, History::All).is_err());
    assert!(db.history("Unknown", 1, History::All).is_err());
    assert_eq!(
        db.history("Relay", 1, History::All).unwrap()["events"][0]["event"],
        "prototype"
    );
    let mut revisions = Vec::new();
    for through in [37, 27, 17, 7] {
        let page = db.history("Atlas", through, History::All).unwrap();
        assert_eq!(page["workspace"], workspace);
        let events = page["events"].as_array().unwrap();
        assert!(events.len() <= 10);
        revisions.extend(
            events
                .iter()
                .map(|event| event["revision"].as_i64().unwrap()),
        );
    }
    assert_eq!(revisions, (1..=37).rev().collect::<Vec<_>>());
    assert_eq!(db.snapshot().unwrap(), report);
    let read = db.act(action(37, "seen")).unwrap();
    assert_eq!(read["projects"][0]["unread"], 0);
    assert_eq!(read["projects"][0]["revision"], 37);
    assert_eq!(read["activity"], report["activity"]);
}

#[test]
fn concurrent_walkthrough_writers_choose_once() {
    use grand_line::config::{ActionConflict, Walkthrough};
    use std::{sync::Barrier, thread};
    let ws = Workspace::new("walkthrough-concurrent");
    let path = ws.0.join("demo.sqlite");
    let mut first = Walkthrough::open(&path).unwrap();
    let second = Walkthrough::open(&path).unwrap();
    let before = first.snapshot().unwrap();
    let barrier = Barrier::new(2);
    let writer = |mut db: Walkthrough, index: u8| {
        let action = serde_json::from_value(serde_json::json!({
            "workspace":before["workspace"], "project":"Atlas", "revision":1, "command":{"choose":index}
        })).unwrap();
        barrier.wait();
        db.act(action)
    };
    let results = thread::scope(|scope| {
        let other = scope.spawn(|| writer(second, 1));
        [writer(first, 0), other.join().unwrap()]
    });
    let winner = results.iter().position(Result::is_ok).unwrap();
    assert!(
        results[1 - winner]
            .as_ref()
            .unwrap_err()
            .is::<ActionConflict>()
    );
    let after = Walkthrough::open(&path).unwrap().snapshot().unwrap();
    assert_eq!(&after, results[winner].as_ref().unwrap());
    assert_eq!(after["projects"][0]["choice"], winner);
    assert_eq!(after["projects"][0]["evidence"]["passed"], winner == 1);
    assert_eq!(after["capacity"], before["capacity"]);
}

#[test]
fn start_view_survives_restart_without_advancing_a_project() {
    use grand_line::config::{ActionConflict, Walkthrough};
    use serde_json::json;
    let ws = Workspace::new("walkthrough-start");
    let path = ws.0.join("demo.sqlite");
    let mut first = Walkthrough::open(&path).unwrap();
    let mut second = Walkthrough::open(&path).unwrap();
    let before = first.snapshot().unwrap();
    let set = |project: &str, version: i64, layout: &str| {
        serde_json::from_value(json!({
            "workspace":before["workspace"], "project":project, "revision":1,
            "command":{"start_view":{"version":version,"layout":layout}}
        }))
        .unwrap()
    };
    assert_eq!(
        before["start_view"],
        json!({"project":"Atlas","version":1,"layout":"board"})
    );
    let saved = first.act(set("Prism", 1, "graph")).unwrap();
    assert_eq!(
        saved["start_view"],
        json!({"project":"Prism","version":2,"layout":"graph"})
    );
    for key in ["projects", "activity", "capacity"] {
        assert_eq!(saved[key], before[key]);
    }
    assert!(
        second
            .act(set("Relay", 1, "board"))
            .unwrap_err()
            .is::<ActionConflict>()
    );
    assert_eq!(second.snapshot().unwrap(), saved);
    drop(first);
    drop(second);
    assert_eq!(Walkthrough::open(&path).unwrap().snapshot().unwrap(), saved);
}

#[test]
fn walkthrough_reserves_protect_used_points_and_preserve_decisions() {
    use grand_line::config::{Action, Walkthrough};
    use serde_json::json;
    let ws = Workspace::new("walkthrough-reserves");
    let path = ws.0.join("demo.sqlite");
    let mut db = Walkthrough::open_catch_up(&path).unwrap();
    let original = db.snapshot().unwrap();
    let mut second = Walkthrough::open_catch_up(&path).unwrap();
    let request = |policy: i64, provider: &str, points: u8| json!({"workspace":original["workspace"], "policy":policy, "provider":provider, "reserve":points});
    let change = |policy, provider: &str, points| {
        serde_json::from_value::<Action>(request(policy, provider, points)).unwrap()
    };
    let mut other = request(1, "codex", 35);
    other["workspace"] = json!("wrong");
    assert!(db.act(serde_json::from_value(other).unwrap()).is_err());
    let mut mixed = request(1, "codex", 35);
    mixed["command"] = json!("pause");
    assert!(serde_json::from_value::<Action>(mixed).is_err());
    for (provider, points) in [
        ("codex", 86),
        ("antigravity", 16),
        ("pi", 1),
        ("codex", 20),
        ("codex", 255),
    ] {
        assert!(db.act(change(1, provider, points)).is_err());
    }
    assert_eq!(db.snapshot().unwrap(), original);
    let full = db.act(change(1, "codex", 85)).unwrap();
    assert_eq!(full["capacity"]["active_revision"], 2);
    assert_eq!(
        full["capacity"]["balances"]["codex"],
        json!({"used":15,"reserved":85,"available":0})
    );
    assert!(second.act(change(1, "antigravity", 0)).is_err());
    assert_eq!(second.snapshot().unwrap(), full);
    let released = second.act(change(2, "antigravity", 0)).unwrap();
    assert_eq!(
        released["capacity"]["balances"]["antigravity"]["available"],
        15
    );
    assert_eq!(
        released["capacity"]["recent"],
        original["capacity"]["recent"]
    );
    for key in ["projects", "activity", "start_view", "workspace"] {
        assert_eq!(released[key], original[key]);
    }
    drop(db);
    drop(second);
    assert_eq!(
        Walkthrough::open_catch_up(&path)
            .unwrap()
            .snapshot()
            .unwrap(),
        released
    );
}

#[test]
fn routing_preview_matches_claims_without_mutating_the_workspace() {
    use grand_line::config::{Claim, Settings, Walkthrough};
    use serde_json::json;
    let ws = Workspace::new("preview-route");
    for (provider, reserve, points, expected) in [
        ("antigravity", 0, 15, "antigravity"),
        ("antigravity", 1, 15, "codex"),
        ("codex", 70, 15, "codex"),
        ("codex", 71, 15, "blocked"),
        ("codex", 85, 5, "antigravity"),
        ("codex", 85, 6, "blocked"),
    ] {
        let path = ws.0.join(format!("{provider}-{reserve}-{points}.sqlite"));
        let mut db = Walkthrough::open(&path).unwrap();
        let initial = db.snapshot().unwrap();
        let original = fs::read(&path).unwrap();
        let preview = db.preview_route(provider, reserve, points).unwrap();
        assert_eq!(preview["workspace"], initial["workspace"]);
        assert_eq!(preview["policy"], 1);
        assert_eq!(
            preview["route"]["provider"].as_str().unwrap_or("blocked"),
            expected
        );
        for (name, held, cost) in [
            ("codex", 86, 1),
            ("codex", 20, 0),
            ("codex", 0, 101),
            ("pi", 0, 1),
        ] {
            assert!(db.preview_route(name, held, cost).is_err());
        }
        assert_eq!(db.snapshot().unwrap(), initial);
        assert_eq!(fs::read(&path).unwrap(), original);
        db.act(
            serde_json::from_value(json!({
                "workspace":initial["workspace"],"policy":1,"provider":provider,"reserve":reserve
            }))
            .unwrap(),
        )
        .unwrap();
        drop(db);
        let mut settings = Settings::open(&path).unwrap();
        let report = settings
            .simulate(
                "walkthrough",
                Some(Claim {
                    project: "Atlas",
                    unit: "next",
                    role: "implementation",
                    points,
                }),
            )
            .unwrap();
        let decision = &report["decision"];
        assert_eq!(preview["route"]["provider"], decision["provider"]);
        assert_eq!(preview["route"]["skipped"], decision["skipped"]);
        if expected == "blocked" {
            assert_eq!(decision["state"], "blocked");
        } else {
            assert_eq!(preview["route"]["fallback"], decision["fallback"]);
        }
    }
}

#[test]
fn decision_pages_skip_activity_without_losing_the_pinned_revision() {
    use grand_line::config::Walkthrough;
    use serde_json::json;
    let ws = Workspace::new("decision-pages");
    let mut db = Walkthrough::open(&ws.0.join("demo.sqlite")).unwrap();
    let workspace = db.snapshot().unwrap()["workspace"].clone();
    for revision in 1..=23 {
        let command = if revision % 2 == 1 {
            json!({"choose":(revision / 2) % 2})
        } else {
            json!("reopen")
        };
        db.act(
            serde_json::from_value(json!({
                "workspace":workspace, "project":"Relay", "revision":revision, "command":command
            }))
            .unwrap(),
        )
        .unwrap();
    }
    let before = db.snapshot().unwrap();
    let page = db.history("Relay", 23, History::Decisions).unwrap();
    let rows = page["events"].as_array().unwrap();
    assert_eq!(rows.len(), 10);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row["revision"], 22 - 2 * index);
        assert_eq!(row["event"], "chosen");
        assert_eq!(row["evidence"]["passed"], index % 2 == 0);
    }
    assert_eq!(page["next"], 2);
    let oldest = db.history("Relay", 2, History::Decisions).unwrap();
    assert_eq!(oldest["events"].as_array().unwrap().len(), 1);
    assert_eq!(oldest["events"][0]["revision"], 2);
    assert!(oldest["next"].is_null());
    assert_eq!(
        db.history("Atlas", 1, History::Decisions).unwrap()["events"],
        json!([])
    );
    assert!(db.history("Relay", 25, History::Decisions).is_err());
    assert!(db.history("Unknown", 1, History::Decisions).is_err());
    assert_eq!(db.snapshot().unwrap(), before);
}
