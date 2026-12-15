mod dashboard;
mod host;
#[cfg(test)]
mod polling;
use grand_line::{checkpoint::Checkpoint, config, journal::Journal};
use std::{env, error::Error, path::Path, process::Command};
use tiny_http::{Header, Response, Server};

type Outcome = Result<(), Box<dyn Error + Send + Sync>>;

const SETTINGS: &str = "grand-line-settings.sqlite";
const CHECKPOINT_HELP: &str = "checkpoint propose <goal> | serve | status | approve <revision> | decline <revision> | verify <revision> | cancel <revision> | recover <revision>";

fn main() -> Outcome {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("host") => {
            let mut monitor = host::Monitor::default();
            monitor.sample();
            std::thread::sleep(std::time::Duration::from_millis(250));
            println!("{}", serde_json::to_string(&monitor.sample())?);
            Ok(())
        }
        Some("walkthrough") => dashboard::run(&args[1..]),
        Some("serve") => serve(View::Prototype(args.get(1).map(String::as_str))),
        Some("checkpoint") => {
            let mut db=Checkpoint::open(Path::new("grand-line-prototype.sqlite"))?;
            let value=||args.get(2).ok_or("expected goal or revision");
            let snapshot=match args.get(1).map(String::as_str) {
                Some("serve")=>return serve(View::Checkpoint(db)),
                Some("propose")=>db.propose(value()?)?,
                Some("approve"|"decline")=>db.decide(value()?.parse()?,args[1]=="approve")?,
                Some("verify")=>db.verify(value()?.parse()?)?,
                Some("cancel")=>db.cancel(value()?.parse()?)?,
                Some("recover")=>db.recover(value()?.parse()?)?,
                Some("status")=>db.latest()?,
                _=>return Err(CHECKPOINT_HELP.into())
            };
            println!("{}",serde_json::to_string(&snapshot)?);
            Ok(())
        },
        Some("usage") => {
            println!("{}", grand_line::usage::codex()?);
            Ok(())
        }
        Some("simulate") => simulate(&args[1..]),
        Some("config") => configuration(&args[1..]),
        Some("doctor") => {
            let (save, target) = match &args[1..] {
                [] => (None, None),
                [flag] if flag == "--save" => (Some(Path::new(SETTINGS)), None),
                [target] => (None, Some(target.as_str())),
                [flag, target] if flag == "--save" => (Some(Path::new(SETTINGS)), Some(target.as_str())),
                _ => return Err("doctor [--save] [tool]".into()),
            };
            for (cli, state) in config::doctor(save, target)? {
                println!("{cli}  {state}");
            }
            Ok(())
        }
        Some("demo") => demo(Path::new(args.get(1).map_or(":memory:", String::as_str))),
        _ => Err(
            "usage: grand-line walkthrough [--scratch | --catch-up] [--port <number>] | host | simulate | checkpoint | serve [source] | usage | demo [scratch.sqlite] | doctor | config <source>"
                .into(),
        ),
    }
}

fn simulate(args: &[String]) -> Outcome {
    if let [scenario, cmd] = args
        && cmd == "serve"
    {
        // Initialize the schema once, then relinquish write access before serving.
        config::Settings::open(Path::new(SETTINGS))?.simulate(scenario, None)?;
        return serve(View::Capacity(
            scenario,
            config::Settings::read_only(Path::new(SETTINGS))?,
        ));
    }
    let mut db = config::Settings::open(Path::new(SETTINGS))?;
    let report = match args {
        [scenario, cmd] if cmd == "status" => db.simulate(scenario, None)?,
        [scenario, cmd, project, unit, expected, checks @ ..] if cmd == "approve-contract" => {
            db.approve_contract(scenario, project, unit, expected.parse()?, checks)?
        }
        [scenario, cmd, project, unit, repo, pending] if cmd == "checkpoint-git" => {
            db.checkpoint_git(scenario, project, unit, Path::new(repo), pending)?
        }
        [scenario, cmd, project, unit, repo, contract, policy] if cmd == "reassess-git" => db
            .reassess(
                scenario,
                project,
                unit,
                config::Base::Repository(Path::new(repo)),
                Some(contract.parse()?),
                policy.parse()?,
            )?,
        [scenario, cmd, project, unit, base, policy] if cmd == "reassess" => db.reassess(
            scenario,
            project,
            unit,
            config::Base::Label(base),
            None,
            policy.parse()?,
        )?,
        [scenario, cmd, project, unit, repo, next, cost] if cmd == "resume-git" => db.resume(
            scenario,
            project,
            unit,
            config::Base::Repository(Path::new(repo)),
            next,
            cost.parse()?,
        )?,
        [scenario, cmd, project, unit, base, evidence, pending] if cmd == "checkpoint" => db
            .checkpoint(
                scenario,
                config::Handoff {
                    project,
                    unit,
                    base,
                    evidence,
                    pending,
                },
            )?,
        [scenario, cmd, project, unit, base, next, cost] if cmd == "resume" => db.resume(
            scenario,
            project,
            unit,
            config::Base::Label(base),
            next,
            cost.parse()?,
        )?,
        [scenario, cmd, project, unit, role, cost] if cmd == "claim" => db.simulate(
            scenario,
            Some(config::Claim {
                project,
                unit,
                role,
                points: cost.parse()?,
            }),
        )?,
        _ => {
            return Err(
                "simulate <scenario> status | serve | approve-contract <project> <unit> <current-revision> <checks...> | claim <project> <unit> <role> <points> | checkpoint <project> <unit> <base> <evidence> <pending> | reassess <project> <unit> <base> <policy> | reassess-git <project> <unit> <repo> <contract> <policy> | resume <project> <unit> <base> <successor> <points> | checkpoint-git <project> <unit> <repo> <pending> | resume-git <project> <unit> <repo> <successor> <points>"
                    .into(),
            );
        }
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn configuration(args: &[String]) -> Outcome {
    let open = || config::Settings::open(Path::new(SETTINGS));
    let status = match args {
        [cmd] if cmd == "status" => open()?.status()?,
        [cmd, source] if cmd == "stage" => open()?.stage(source)?,
        [cmd, ticket] if cmd == "activate" => open()?.activate(ticket)?,
        [cmd, revision] if cmd == "rollback" => open()?.rollback(revision.parse()?)?,
        [source] => {
            println!("{}", config::preview(source)?);
            return Ok(());
        }
        _ => return Err(
            "config <source> | stage <source> | status | activate <ticket> | rollback <revision>"
                .into(),
        ),
    };
    println!("{}", serde_json::to_string_pretty(&status)?);
    Ok(())
}

fn demo(path: &Path) -> Outcome {
    let mut db = Journal::open(path)?;
    db.recover()?;
    if db.claim("fixture", 15)?.is_some() {
        println!("Dispatch using simulated capacity. Running a local Git version probe.");
        let status = Command::new("git").arg("--version").status()?;
        if !status.success() {
            return Err("probe failed, restart to reconcile".into());
        }
        db.finish("fixture", "Git version probe passed")?;
    }
    for recipient in ["worker", "reviewer", "owner"] {
        for event in db.events(recipient, 0)? {
            println!("{}", serde_json::to_string(&event)?);
        }
    }
    Ok(())
}

enum View<'a> {
    Prototype(Option<&'a str>),
    Checkpoint(Checkpoint),
    Capacity(&'a str, config::Settings),
}

fn capacity_report(
    db: &mut config::Settings,
    scenario: &str,
    monitor: &mut host::Monitor,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let mut report = db.simulate(scenario, None)?;
    report["host"] = serde_json::to_value(monitor.sample())?;
    Ok(serde_json::to_string(&report)?)
}

fn serve(mut view: View<'_>) -> Outcome {
    let settings = match &view {
        View::Prototype(Some(source)) => config::preview(source)?,
        View::Prototype(None) if Path::new(SETTINGS).try_exists()? => {
            config::Settings::open(Path::new(SETTINGS))?.active()?
        }
        _ => "{}".into(),
    };
    let index = include_str!("../ui/index.html").replace(
        "<head>",
        &format!("<head><script>window.grandLine={settings}</script>"),
    );
    let server = Server::http("127.0.0.1:4783")?;
    println!("Grand Line prototype at http://127.0.0.1:4783/");
    let mut monitor = host::Monitor::default();
    for request in server.incoming_requests() {
        if !request
            .headers()
            .iter()
            .any(|h| h.field.equiv("Host") && h.value.as_str() == "127.0.0.1:4783")
        {
            let _ = request.respond(Response::empty(403));
            continue;
        }
        let snapshot;
        let (mime, body) = match (request.url().split('?').next().unwrap_or("/"), &mut view) {
            ("/" | "/index.html", View::Capacity(..)) => {
                ("text/html", include_str!("../ui/capacity.html"))
            }
            ("/capacity.js", View::Capacity(..)) => {
                ("text/javascript", include_str!("../ui/capacity.js"))
            }
            ("/report", View::Capacity(scenario, db)) => {
                let Ok(body) = capacity_report(db, scenario, &mut monitor) else {
                    let _ = request.respond(Response::empty(503));
                    continue;
                };
                snapshot = body;
                ("application/json", snapshot.as_str())
            }
            ("/" | "/index.html", View::Checkpoint(_)) => {
                ("text/html", include_str!("../ui/live.html"))
            }
            ("/live.js", View::Checkpoint(_)) => ("text/javascript", include_str!("../ui/live.js")),
            ("/events", View::Checkpoint(db)) => {
                let after = match request.url().split_once('?') {
                    None => None,
                    Some((_, query)) => match query
                        .strip_prefix("after=")
                        .and_then(|s| s.parse::<i64>().ok())
                        .filter(|n| *n >= 0)
                    {
                        Some(n) => Some(n),
                        None => {
                            let _ = request.respond(Response::empty(400));
                            continue;
                        }
                    },
                };
                let Ok(page) = db.page(after) else {
                    let _ = request.respond(Response::empty(503));
                    continue;
                };
                snapshot = serde_json::to_string(&page)?;
                ("application/json", snapshot.as_str())
            }
            ("/snapshot", View::Checkpoint(db)) => {
                let Ok(state) = db.latest() else {
                    let _ = request.respond(Response::empty(404));
                    continue;
                };
                snapshot = serde_json::to_string(&state)?;
                ("application/json", snapshot.as_str())
            }
            ("/" | "/index.html", View::Prototype(_)) => ("text/html", index.as_str()),
            ("/prototype.js", View::Prototype(_)) => {
                ("text/javascript", include_str!("../ui/prototype.js"))
            }
            ("/prototype.css", _) => ("text/css", include_str!("../ui/prototype.css")),
            _ => {
                let _ = request.respond(Response::empty(404));
                continue;
            }
        };
        let header = Header::from_bytes("Content-Type", format!("{mime}; charset=utf-8")).unwrap();
        let _ = request.respond(
            Response::from_string(body)
                .with_header(header)
                .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
        );
    }
    Ok(())
}
