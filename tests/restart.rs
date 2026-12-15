use grand_line::journal::Journal;
use std::{fs, process::Command};

#[test]
fn restart_keeps_unconfirmed_work_out_of_dispatch() {
    let path = std::env::temp_dir().join(format!(
        "grand-line-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut db = Journal::open(&path).unwrap();
    assert!(db.claim("fixture", 15).unwrap().is_some());
    drop(db);
    for _ in 0..2 {
        let output = Command::new(env!("CARGO_BIN_EXE_grand-line"))
            .arg("demo")
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(!text.contains("Running a local"));
        assert_eq!(text.matches("needs reconciliation").count(), 1);
    }
    fs::remove_file(path).unwrap();
}
