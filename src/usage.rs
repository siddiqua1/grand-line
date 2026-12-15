//! Read-only Codex usage probe. Never forward raw provider replies.
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

fn windows(reply: &Value) -> Option<Value> {
    if reply["id"] != 2 {
        return None;
    }
    let limits = &reply["result"]["rateLimits"];
    let mut result = json!({});
    for key in ["primary", "secondary"] {
        let window = &limits[key];
        if let Some(used) = window["usedPercent"].as_u64().filter(|v| *v <= 100) {
            result[key] = json!({"remainingPercent":100-used,"minutes":window["windowDurationMins"].as_u64(),"reset":window["resetsAt"].as_u64()});
        }
    }
    Some(result)
}

pub fn codex() -> Result<Value, String> {
    let mut child = Command::new("codex")
        .args(["app-server", "--listen", "stdio://"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Codex unavailable")?;
    let mut tx = child.stdin.take().unwrap();
    let rx = child.stdout.take().unwrap();
    let (send, receive) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut input = BufReader::new(rx).lines();
        let init = json!({"method":"initialize","id":1,"params":{"clientInfo":{"name":"grand_line","version":"0.1.0","title":"Grand Line"}}});
        writeln!(tx, "{init}").ok()?;
        for line in input.by_ref() {
            let value: Value = serde_json::from_str(&line.ok()?).ok()?;
            if value["id"] == 1 {
                value.get("result")?;
                break;
            }
        }
        writeln!(tx, "{}", json!({"method":"initialized"})).ok()?;
        writeln!(
            tx,
            "{}",
            json!({"method":"account/rateLimits/read","id":2,"params":{}})
        )
        .ok()?;
        for line in input {
            let value: Value = serde_json::from_str(&line.ok()?).ok()?;
            if let Some(data) = windows(&value) {
                send.send(data).ok()?;
                break;
            }
        }
        Some(())
    });
    let result = receive.recv_timeout(Duration::from_secs(12));
    let _ = child.kill();
    let _ = child.wait();
    result
        .ok()
        .filter(|v| v != &json!({}))
        .ok_or_else(|| "Codex limits unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_quota_fields_leave_the_adapter() {
        let input = json!({"id":2,"result":{"account":"hidden","rateLimits":{"primary":{"usedPercent":73,"other":"hidden"},"secondary":{"usedPercent":130}}}});
        assert_eq!(
            windows(&input),
            Some(json!({"primary":{"remainingPercent":27,"minutes":null,"reset":null}}))
        );
        assert!(windows(&json!({"id":1})).is_none());
    }
}
