//! Local sample checks. Bump the contract when inputs or criteria change.
use serde_json::{Value, json};

pub(super) const CONTRACT: i64 = 1;

pub(super) fn run(project: &str, choice: u8) -> Value {
    let checks = match project {
        "Atlas" => ["Lak", "View"].map(|query| {
            let trail = "Lake View";
            let found = if choice == 0 {
                trail.starts_with(query)
            } else {
                trail.split_whitespace().any(|word| word.starts_with(query))
            };
            json!({"criterion":format!("Find {trail} with “{query}”"),
                "observed":if found {"Match"} else {"No match"}, "passed":found})
        }),
        "Relay" => [25_u32, 110].map(|recovery| {
            let interval = if choice == 0 { 30 } else { 120 };
            let delivery = recovery.div_ceil(interval) * interval;
            let delay = delivery - recovery;
            json!({"criterion":format!("Deliver within 30 s of reconnecting at {recovery} s"),
                "observed":format!("Delivered at {delivery} s · {delay} s delay"),"passed":delay<=30})
        }),
        "Prism" => [360, 1280].map(|width| {
            let image = if choice == 0 { width / 2 } else { width };
            json!({"criterion":format!("Keep each image at least 240 px wide on a {width} px screen"),
                "observed":format!("{image} px per image"), "passed":image>=240})
        }),
        _ => unreachable!("only seeded projects have decisions"),
    };
    json!({"passed":checks.iter().all(|c| c["passed"]==true),"checks":checks})
}

/// The fixture has one fork and one join. Only current evidence can close the join.
pub(super) fn workflow(
    project: &str,
    chosen: bool,
    paused: bool,
    evidence: Option<&Value>,
) -> Value {
    let cases = match project {
        "Atlas" => ["Search “Lak”", "Search “View”"],
        "Relay" => ["25 s outage", "110 s outage"],
        "Prism" => ["360 px screen", "1280 px screen"],
        _ => return Value::Null,
    };
    let decision = match (chosen, paused) {
        (true, _) => "selected",
        (false, true) => "paused",
        (false, false) => "open",
    };
    let mut nodes = vec![
        json!({"id":"prototype","label":"Prototype","requires":[],"state":"ready"}),
        json!({"id":"decision","label":"Decision","requires":["prototype"],"state":decision}),
    ];
    let mut blockers = Vec::new();
    for (i, label) in cases.into_iter().enumerate() {
        let id = format!("check-{i}");
        let result = evidence.map(|e| &e["checks"][i]);
        let state = match result {
            Some(check) if check["passed"] == true => "passed",
            Some(_) => "failed",
            None if chosen => "expired",
            None => "waiting",
        };
        if state != "passed" {
            blockers.push(id.clone());
        }
        nodes.push(
            json!({"id":id, "label":label, "requires":["decision"], "state":state,
            "check": i}),
        );
    }
    nodes.push(
        json!({"id":"result","label":"Sample result","requires":["check-0","check-1"],
        "state": if blockers.is_empty() {"passed"} else {"blocked"}, "blockers":blockers}),
    );
    json!(nodes)
}
