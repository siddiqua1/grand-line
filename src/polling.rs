//! Exercise the same read-only query, host sample and serialization as /report.
use super::{
    Outcome, capacity_report,
    config::{Claim, Handoff, Settings},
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

#[test]
fn polling_leaves_populated_workspace_unchanged() -> Outcome {
    let dir = PathBuf::from(format!("polling-{}.sqlite.d", std::process::id()));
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
