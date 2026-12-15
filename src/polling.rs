//! Exercise the same read-only query, host sample and serialization as /report.
use super::{
    Outcome, capacity_report,
    config::{Base, Claim, Handoff, Settings},
    host::Monitor,
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, time::Instant};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn populated(name: &str) -> Result<Fixture, Box<dyn std::error::Error + Send + Sync>> {
    let dir = PathBuf::from(format!("polling-{name}-{}.sqlite.d", std::process::id()));
    fs::create_dir(&dir)?;
    let fixture = Fixture(dir);
    let path = fixture.0.join("settings.sqlite");
    {
        let mut db = Settings::open(&path)?;
        let staged = db.stage("grand-line.toml")?;
        db.activate(staged["ticket"].as_str().unwrap())?;
        for i in 0..30 {
            let project = &format!("project-{i}");
            db.simulate(
                "bench",
                Some(Claim {
                    project,
                    unit: "build",
                    role: "implementation",
                    points: 3,
                }),
            )?;
            db.checkpoint(
                "bench",
                Handoff {
                    project,
                    unit: "build",
                    base: "base",
                    evidence: "tests",
                    pending: "review",
                },
            )?;
        }
    }
    Ok(fixture)
}

#[test]
fn polling_leaves_populated_workspace_unchanged() -> Outcome {
    let fixture = populated("idle")?;
    let path = fixture.0.join("settings.sqlite");
    let original = fs::read(&path)?;
    let modified = fs::metadata(&path)?.modified()?;
    let mut reader = Settings::read_only(&path)?;
    let mut monitor = Monitor::default();
    let snapshot = |reader: &mut Settings, monitor: &mut Monitor| -> Value {
        let body = capacity_report(reader, "bench", monitor).unwrap();
        let mut report: Value = serde_json::from_str(&body).unwrap();
        report.as_object_mut().unwrap().remove("host");
        report
    };
    let report = snapshot(&mut reader, &mut monitor);
    assert_eq!(report["projects"].as_object().unwrap().len(), 30);
    assert_eq!(report["pending_handoffs"].as_array().unwrap().len(), 30);
    assert_eq!(report["balances"]["antigravity"]["used"], 90);
    for _ in 0..10 {
        capacity_report(&mut reader, "bench", &mut monitor)?;
    }
    let polls = if cfg!(debug_assertions) { 20 } else { 1000 };
    let mut times = vec![0; polls];
    let before = json!(monitor.sample());
    let mut midpoint = Value::Null;
    for (i, time) in times.iter_mut().enumerate() {
        if i == polls / 2 {
            midpoint = json!(monitor.sample());
        }
        let start = Instant::now();
        let body = capacity_report(&mut reader, "bench", &mut monitor)?;
        *time = start.elapsed().as_micros();
        std::hint::black_box(body);
    }
    let after = json!(monitor.sample());
    times.sort_unstable();
    assert_eq!(snapshot(&mut reader, &mut monitor), report);
    drop(reader);
    assert_eq!(fs::read(&path)?, original);
    assert_eq!(fs::metadata(&path)?.modified()?, modified);
    assert_eq!(fs::read_dir(&fixture.0)?.count(), 1);
    let writes = "process_write_bytes_since_baseline";
    let delta = after[writes]
        .as_u64()
        .zip(before[writes].as_u64())
        .and_then(|(end, start)| end.checked_sub(start));
    println!(
        "{}",
        json!({
            "polls":polls,"median_us":times[polls/2],"p95_us":times[polls*95/100],
            "rss_start_bytes":before["process_rss_bytes"],
            "rss_mid_bytes":midpoint["process_rss_bytes"],
            "rss_end_bytes":after["process_rss_bytes"],
            "write_bytes":delta
        })
    );
    Ok(())
}

// The writer transfers projects in order, so every committed snapshot has a
// known prefix of successful transfers followed by a suffix of pending ones.
fn check_snapshot(report: &Value) -> (usize, usize) {
    let codex = &report["balances"]["codex"];
    let used = codex["used"].as_u64().unwrap() as usize;
    let transferred = used / 4;
    assert_eq!(used % 4, 0);
    assert!(used <= 80);
    assert_eq!(codex["available"], 80 - used);
    assert_eq!(report["balances"]["antigravity"]["used"], 90);
    let pending = report["pending_handoffs"].as_array().unwrap();
    assert_eq!(pending.len(), 30 - transferred);
    let blocked = pending
        .iter()
        .filter(|item| !item["capacity_block"].is_null())
        .count();
    if blocked > 0 {
        assert_eq!(used, 80);
    }
    for i in 0..30 {
        let project = format!("project-{i}");
        let totals = &report["projects"][&project];
        assert_eq!(totals["antigravity"], 3);
        let handoff = pending.iter().find(|item| item["project"] == project);
        if i < transferred {
            assert_eq!(totals["codex"], 4);
            assert!(handoff.is_none());
        } else {
            assert!(totals["codex"].is_null());
            let block = &handoff.unwrap()["capacity_block"];
            if i < transferred + blocked {
                assert_eq!(block["routes"][0]["shortfall"], 4);
            } else {
                assert!(block.is_null());
            }
        }
    }
    assert_eq!(report["recent"].as_array().unwrap().len(), 10);
    for (n, claim) in report["recent"].as_array().unwrap().iter().enumerate() {
        if n < transferred {
            assert_eq!(claim["project"], format!("project-{}", transferred - 1 - n));
            assert_eq!(claim["resumed_from"], "build");
            assert_eq!(claim["provider"], "codex");
        } else {
            assert_eq!(claim["provider"], "antigravity");
        }
    }
    (transferred, blocked)
}

#[test]
fn polling_during_transfers_observes_only_complete_snapshots() -> Outcome {
    let fixture = populated("busy")?;
    let path = fixture.0.join("settings.sqlite");
    let mut reader = Settings::read_only(&path)?;
    let mut monitor = Monitor::default();
    let mut poll = || {
        let body = capacity_report(&mut reader, "bench", &mut monitor).unwrap();
        check_snapshot(&serde_json::from_str(&body).unwrap())
    };
    assert_eq!(poll(), (0, 0));
    let (start, go) = std::sync::mpsc::sync_channel(0);
    let (done, commit) = std::sync::mpsc::sync_channel(0);
    let writer = std::thread::spawn(move || -> Outcome {
        let mut db = Settings::open(&path)?;
        for i in 0..30 {
            go.recv()?;
            db.resume(
                "bench",
                &format!("project-{i}"),
                "build",
                Base::Label("base"),
                "finish",
                4,
            )?;
            done.send(())?;
        }
        Ok(())
    });
    for step in 1usize..=30 {
        start.send(())?;
        let (moved, blocked) = poll();
        assert!((step - 1..=step).contains(&(moved + blocked)));
        commit.recv()?;
        assert_eq!(poll(), (step.min(20), step.saturating_sub(20)));
    }
    writer.join().unwrap()?;
    Ok(())
}
