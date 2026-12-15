use grand_line::{config, journal::Journal};
use std::{env, error::Error, fs, path::Path, process::Command};
use tiny_http::{Header, Response, Server};

type Outcome = Result<(), Box<dyn Error + Send + Sync>>;

fn main() -> Outcome {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("serve") => serve(),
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
            "usage: grand-line serve | usage | demo [scratch.sqlite] | doctor | config <source>"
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

fn serve() -> Outcome {
    let server = Server::http("127.0.0.1:4783")?;
    println!("Grand Line prototype at http://127.0.0.1:4783/");
    for request in server.incoming_requests() {
        let path = request.url().split('?').next().unwrap_or("/");
        let file = if path == "/" {
            "index.html"
        } else {
            path.trim_start_matches('/')
        };
        let mime = match file.rsplit_once('.').map(|(_, ext)| ext) {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            _ => "",
        };
        if !mime.is_empty()
            && file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
            && let Ok(data) = fs::read(Path::new("ui").join(file))
        {
            let header = Header::from_bytes("Content-Type", mime).unwrap();
            let _ = request.respond(Response::from_data(data).with_header(header));
        } else {
            let _ = request.respond(Response::empty(404));
        }
    }
    Ok(())
}
