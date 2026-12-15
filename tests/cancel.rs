#![cfg(target_os = "linux")]

use grand_line::checkpoint::Checkpoint;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    thread,
    time::{Duration, Instant},
};

#[test]
fn cancellation_stops_the_probe_group_and_consumes_approval() {
    check_group(true);
}

#[test]
fn normal_exit_also_stops_background_processes() {
    check_group(false);
}

fn check_group(cancel: bool) {
    let dir = std::env::current_dir()
        .unwrap()
        .join(format!("cancel-{cancel}-{}.sqlite.d", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let git = dir.join("git");
    fs::write(
        &git,
        format!(
            "#!/bin/sh\n/bin/sleep 10 &\necho $! > descendant\n{}\n",
            if cancel { "wait" } else { "exit 0" }
        ),
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    let mut db = Checkpoint::open(&dir.join("grand-line-prototype.sqlite")).unwrap();
    db.propose("disposable fixture").unwrap();
    db.decide(1, true).unwrap();
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_grand-line"))
        .current_dir(&dir)
        .env("PATH", &dir)
        .args(["checkpoint", "verify", "2"])
        .spawn()
        .unwrap();
    let start = Instant::now();
    let descendant = loop {
        if let Some(pid) = fs::read_to_string(dir.join("descendant"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        {
            break pid;
        }
        assert!(start.elapsed() < Duration::from_secs(3));
        thread::sleep(Duration::from_millis(10));
    };
    if cancel {
        assert!(db.cancel(2).is_err());
        assert_eq!(
            db.cancel(3).unwrap().state,
            "Git probe cancellation requested"
        );
        assert!(db.cancel(3).is_err());
    }
    assert!(supervisor.wait().unwrap().success());
    assert_eq!(
        db.latest().unwrap().state,
        if cancel {
            "Git probe cancelled"
        } else {
            "Git version probe passed"
        }
    );
    assert!(db.verify(2).is_err());
    assert!(db.recover(4).is_err());
    // An orphan may await reaping by the host's init after it stops.
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        match fs::read_to_string(format!("/proc/{descendant}/status")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Ok(s) if s.contains("State:\tZ") => break,
            Err(e) => panic!("{e}"),
            _ => {}
        }
        assert!(Instant::now() < deadline, "descendant still running");
        thread::sleep(Duration::from_millis(10));
    }
    drop(db);
    fs::remove_dir_all(dir).unwrap();
}
