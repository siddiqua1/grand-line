use grand_line::{config, journal::Journal};
use std::{env, error::Error, path::Path, process::Command};
use tiny_http::{Header, Response, Server};

type Outcome = Result<(), Box<dyn Error + Send + Sync>>;

fn main() -> Outcome {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => serve(args.get(1).map(String::as_str)),
        Some("usage") => {
            println!("{}", grand_line::usage::codex()?);
            Ok(())
        }
        Some("config") => {
            println!(
                "{}",
                config::preview(args.get(1).ok_or("expected a source")?)?
            );
            Ok(())
        }
        Some("doctor") => {
            for cli in ["git", "codex", "agy", "opencode", "claude", "pi"] {
                let ok = Command::new(cli)
                    .arg("--version")
                    .output()
                    .is_ok_and(|out| out.status.success());
                println!("{cli}  {}", if ok { "executable" } else { "unavailable" });
            }
            Ok(())
        }
        Some("demo") => demo(Path::new(args.get(1).map_or(":memory:", String::as_str))),
        _ => Err(
            "usage: grand-line serve [source] | usage | demo [scratch.sqlite] | doctor | config <source>"
                .into(),
        ),
    }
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

fn serve(source: Option<&str>) -> Outcome {
    let settings = source
        .map(config::preview)
        .transpose()?
        .unwrap_or_else(|| "{}".into());
    let index = include_str!("../ui/index.html").replace(
        "<head>",
        &format!("<head><script>window.grandLine={settings}</script>"),
    );
    let server = Server::http("127.0.0.1:4783")?;
    println!("Grand Line prototype at http://127.0.0.1:4783/");
    for request in server.incoming_requests() {
        let (mime, body) = match request.url().split('?').next().unwrap_or("/") {
            "/" | "/index.html" => ("text/html", index.as_str()),
            "/prototype.js" => ("text/javascript", include_str!("../ui/prototype.js")),
            "/prototype.css" => ("text/css", include_str!("../ui/prototype.css")),
            _ => {
                let _ = request.respond(Response::empty(404));
                continue;
            }
        };
        let header = Header::from_bytes("Content-Type", format!("{mime}; charset=utf-8")).unwrap();
        let _ = request.respond(Response::from_string(body).with_header(header));
    }
    Ok(())
}
