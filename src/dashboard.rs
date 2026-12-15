//! Loopback-only controls for the disposable walkthrough workspace.
use crate::{Outcome, host::Monitor};
use grand_line::config::{ActionConflict, History, Walkthrough};
use std::{
    io::{Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Method, Request, Response, Server};

const USAGE: &str = "usage: grand-line walkthrough [--scratch | --catch-up] [--port <number>]";

#[derive(Debug, PartialEq)]
enum Mode {
    Saved,
    Scratch,
    CatchUp,
}

fn options(args: &[String]) -> Result<(Mode, u16), &'static str> {
    let mut mode = Mode::Saved;
    let mut port = None;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--scratch" if mode == Mode::Saved => mode = Mode::Scratch,
            "--catch-up" if mode == Mode::Saved => mode = Mode::CatchUp,
            "--port" if port.is_none() => {
                port = Some(args.next().ok_or(USAGE)?.parse().map_err(|_| USAGE)?)
            }
            _ => return Err(USAGE),
        }
    }
    Ok((mode, port.unwrap_or(4783)))
}

pub fn run(args: &[String]) -> Outcome {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        println!(
            "{USAGE}\nSaves demo state to grand-line-walkthrough.sqlite in the working directory.\n--scratch  Keep changes in memory until exit.\n--catch-up Start or resume mixed sample outcomes in grand-line-catch-up.sqlite.\n--port     Loopback port (default 4783). Use 0 to choose an available port."
        );
        return Ok(());
    }
    let (mode, port) = options(args)?;
    let server = Server::http((std::net::Ipv4Addr::LOCALHOST, port)).map_err(|error| {
        let option = match mode {
            Mode::Saved => "",
            Mode::CatchUp => " --catch-up",
            Mode::Scratch => " --scratch",
        };
        format!("Cannot listen on 127.0.0.1:{port} ({error}). Try walkthrough{option} --port 0.")
    })?;
    let host = server
        .server_addr()
        .to_ip()
        .ok_or("Expected loopback address")?
        .to_string();
    let (mut db, description) = match mode {
        Mode::Saved => (
            Walkthrough::open(Path::new("grand-line-walkthrough.sqlite"))?,
            "saved locally",
        ),
        Mode::Scratch => (
            Walkthrough::open(Path::new(":memory:"))?,
            "temporary, discarded on exit",
        ),
        Mode::CatchUp => (
            Walkthrough::open_catch_up(Path::new("grand-line-catch-up.sqlite"))?,
            "catch-up exercise, saved locally",
        ),
    };
    let mut monitor = Monitor::default();
    monitor.sample();
    println!("Grand Line walkthrough at http://{host}/ · {description} · simulated work only");
    for request in server.incoming_requests() {
        handle(request, &host, &mut db, &mut monitor);
    }
    Ok(())
}

fn exact(request: &Request, field: &'static str, value: &str) -> bool {
    request
        .headers()
        .iter()
        .filter(|h| h.field.equiv(field))
        .map(|h| h.value.as_str())
        .eq([value])
}

fn route(
    request: &mut Request,
    host: &str,
    db: &mut Walkthrough,
    monitor: &mut Monitor,
) -> Result<(&'static str, String), u16> {
    if !exact(request, "Host", host) {
        return Err(403);
    }
    let mut state = match (request.method(), request.url()) {
        (&Method::Get, "/") => {
            return Ok(("text/html", include_str!("../ui/walkthrough.html").into()));
        }
        (&Method::Get, "/walkthrough.css") => {
            return Ok(("text/css", include_str!("../ui/walkthrough.css").into()));
        }
        (&Method::Get, "/walkthrough.js") => {
            return Ok((
                "text/javascript",
                include_str!("../ui/walkthrough.js").into(),
            ));
        }
        (&Method::Get, path) if path.starts_with("/api/route/") => {
            let mut args = path.strip_prefix("/api/route/").ok_or(400u16)?.split('/');
            let provider = args.next().ok_or(400u16)?;
            let reserve = args.next().ok_or(400u16)?.parse().map_err(|_| 400u16)?;
            let points = args.next().ok_or(400u16)?.parse().map_err(|_| 400u16)?;
            if args.next().is_some() {
                return Err(400);
            }
            let preview = db
                .preview_route(provider, reserve, points)
                .map_err(|_| 400u16)?;
            return Ok(("application/json", preview.to_string()));
        }
        (&Method::Get, path) if path.starts_with("/api/history/") => {
            let (name, through) = path
                .strip_prefix("/api/history/")
                .ok_or(400u16)?
                .split_once('/')
                .ok_or(400u16)?;
            let (cursor, mode) = match through.strip_suffix("/decisions") {
                Some(cursor) => (cursor, History::Decisions),
                None => (through, History::All),
            };
            let page = db
                .history(name, cursor.parse().map_err(|_| 400u16)?, mode)
                .map_err(|_| 404u16)?;
            return Ok(("application/json", page.to_string()));
        }
        (&Method::Get, "/api/state") => {
            let version = db.version().map_err(|_| 503u16)?;
            if exact(request, "X-Grand-Line-Version", &version) {
                serde_json::json!({"unchanged":true, "version":version})
            } else {
                let mut snapshot = db.snapshot().map_err(|_| 503u16)?;
                snapshot["version"] = version.into();
                snapshot
            }
        }
        (&Method::Post, "/api/action") => {
            if !exact(request, "Origin", &format!("http://{host}")) {
                return Err(403);
            }
            if !exact(request, "Content-Type", "application/json") {
                return Err(415);
            }
            let size = request.body_length().filter(|n| *n <= 4096).ok_or(413u16)?;
            let mut body = Vec::with_capacity(size);
            request
                .as_reader()
                .take(4097)
                .read_to_end(&mut body)
                .map_err(|_| 400u16)?;
            if body.len() != size {
                return Err(400);
            }
            let action = serde_json::from_slice(&body).map_err(|_| 400u16)?;
            db.act(action).map_err(|err| {
                if err.is::<ActionConflict>() {
                    409u16
                } else {
                    503u16
                }
            })?
        }
        _ => return Err(404),
    };
    state["sampled_at"] = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| 503u16)?
        .as_secs()
        .into();
    state["host"] = serde_json::json!(monitor.sample());
    Ok(("application/json", state.to_string()))
}

fn handle(mut request: Request, host: &str, db: &mut Walkthrough, monitor: &mut Monitor) {
    let (status, mime, body) = match route(&mut request, host, db, monitor) {
        Ok((mime, body)) => (200, mime, body),
        Err(status) => (status, "text/plain", String::new()),
    };
    let mut packet = Vec::with_capacity(body.len() + 512);
    let policy = "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'none'";
    // The entire body is in memory. Keep Content-Length even for assets over 32 KiB.
    let response = Response::from_string(body)
        .with_chunked_threshold(usize::MAX)
        .with_status_code(status)
        .with_header(Header::from_bytes("Content-Type", format!("{mime}; charset=utf-8")).unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
        .with_header(Header::from_bytes("X-Content-Type-Options", "nosniff").unwrap())
        .with_header(Header::from_bytes("Content-Security-Policy", policy).unwrap());
    // Keep headers and body together on persistent loopback connections.
    if response
        .raw_print(
            &mut packet,
            request.http_version().clone(),
            request.headers(),
            request.method() == &Method::Head,
            None,
        )
        .is_ok()
    {
        let mut writer = request.into_writer();
        let _ = writer.write_all(&packet).and_then(|_| writer.flush());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;

    const HOST: &str = "127.0.0.1:4783";

    #[test]
    fn port_is_optional_and_only_accepts_a_single_number() {
        let parse = |input: &str| {
            options(
                &input
                    .split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(parse(""), Ok((Mode::Saved, 4783)));
        assert_eq!(parse("--scratch --port 0"), Ok((Mode::Scratch, 0)));
        assert_eq!(parse("--port 49152 --scratch"), Ok((Mode::Scratch, 49152)));
        assert_eq!(parse("--catch-up"), Ok((Mode::CatchUp, 4783)));
        for invalid in [
            "--catch-up --scratch",
            "--scratch --catch-up",
            "--catch-up --catch-up",
            "--port",
            "--port 65536",
            "--port localhost:22",
            "--port 0 --port 1",
            "--scratch --scratch",
        ] {
            assert!(parse(invalid).is_err());
        }
    }

    #[test]
    fn consecutive_responses_keep_boundaries_and_headers() {
        use std::io::{BufRead, BufReader};
        use std::time::Duration;

        let mut db = Walkthrough::open(Path::new(":memory:")).unwrap();
        let mut monitor = Monitor::default();
        let server = Server::http("127.0.0.1:0").unwrap();
        let timeout = Duration::from_secs(3);
        let mut client =
            BufReader::new(TcpStream::connect(server.server_addr().to_ip().unwrap()).unwrap());
        client.get_ref().set_read_timeout(Some(timeout)).unwrap();
        for (path, status) in [
            ("/walkthrough.js", 200),
            ("/missing", 404),
            ("/api/state", 200),
        ] {
            write!(
                client.get_mut(),
                "GET {path} HTTP/1.1\r\nHost: {HOST}\r\n\r\n"
            )
            .unwrap();
            handle(
                server.recv_timeout(timeout).unwrap().unwrap(),
                HOST,
                &mut db,
                &mut monitor,
            );
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(client.read_line(&mut headers).unwrap() > 0);
            }
            assert!(headers.starts_with(&format!("HTTP/1.1 {status} ")));
            assert!(headers.contains("Cache-Control: no-store"));
            assert!(headers.contains("frame-ancestors 'none'"));
            let size = headers
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let mut body = vec![0; size];
            client.read_exact(&mut body).unwrap();
            match path {
                "/walkthrough.js" => assert_eq!(body, include_bytes!("../ui/walkthrough.js")),
                "/api/state" => {
                    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    assert_eq!(value["projects"].as_array().unwrap().len(), 3);
                }
                _ => assert!(body.is_empty()),
            }
        }
    }

    #[test]
    fn only_same_origin_bounded_demo_actions_change_state() {
        let mut db = Walkthrough::open(Path::new(":memory:")).unwrap();
        let workspace = db.snapshot().unwrap()["workspace"].clone();
        let server = Server::http("127.0.0.1:0").unwrap();
        let mut post = |host: &str, origin: &str, mime: &str, body: &str| {
            let mut client = TcpStream::connect(server.server_addr().to_ip().unwrap()).unwrap();
            write!(client, "POST /api/action HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            handle(
                server.recv().unwrap(),
                HOST,
                &mut db,
                &mut Monitor::default(),
            );
            let mut reply = String::new();
            client.read_to_string(&mut reply).unwrap();
            reply
                .split_whitespace()
                .nth(1)
                .unwrap()
                .parse::<u16>()
                .unwrap()
        };
        let origin = format!("http://{HOST}");
        let mime = "application/json";
        let body = &serde_json::json!({"workspace":workspace,"project":"Atlas","revision":1,"command":{"choose":0}}).to_string();
        let other = &body.replace(workspace.as_str().unwrap(), "other");
        assert_eq!(post(HOST, &origin, mime, other), 409);
        assert_eq!(post("other.invalid", &origin, mime, body), 403);
        assert_eq!(post(HOST, "http://127.0.0.1:4784", mime, body), 403);
        assert_eq!(post(HOST, "null", mime, body), 403);
        assert_eq!(post(HOST, &origin, "text/plain", body), 415);
        assert_eq!(post(HOST, &origin, mime, &" ".repeat(4097)), 413);
        assert_eq!(post(HOST, &origin, mime, "{}"), 400);
        assert_eq!(post(HOST, &origin, mime, body), 200);
        assert_eq!(post(HOST, &origin, mime, body), 409);
        assert_eq!(
            db.snapshot().unwrap()["activity"].as_array().unwrap().len(),
            4
        );
    }
}
