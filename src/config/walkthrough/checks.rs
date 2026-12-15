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
