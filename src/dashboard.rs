//! Loopback-only controls for the disposable walkthrough workspace.
use crate::{Outcome, host::Monitor};
use grand_line::config::{ActionConflict, Walkthrough};
use std::{
    io::{Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Method, Request, Response, Server};

const HOST: &str = "127.0.0.1:4783";

pub fn run(args: &[String]) -> Outcome {
    let (path, mode) = match args {
        [] => ("grand-line-walkthrough.sqlite", "saved locally"),
        [flag] if flag == "--scratch" => (":memory:", "temporary, discarded on exit"),
        _ => return Err("usage: grand-line walkthrough [--scratch]".into()),
    };
    let server = Server::http(HOST)?;
    let mut db = Walkthrough::open(Path::new(path))?;
    let mut monitor = Monitor::default();
    monitor.sample();
    println!("Grand Line walkthrough at http://{HOST}/ · {mode} · simulated work only");
    for request in server.incoming_requests() {
        handle(request, &mut db, &mut monitor);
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
    db: &mut Walkthrough,
    monitor: &mut Monitor,
) -> Result<(&'static str, String), u16> {
    if !exact(request, "Host", HOST) {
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
        (&Method::Get, path) if path.starts_with("/api/history/") => {
            let (name, through) = path
                .strip_prefix("/api/history/")
                .ok_or(400u16)?
                .split_once('/')
                .ok_or(400u16)?;
            let page = db
                .history(name, through.parse().map_err(|_| 400u16)?)
                .map_err(|_| 404u16)?;
            return Ok(("application/json", page.to_string()));
        }
        (&Method::Get, "/api/state") => db.snapshot().map_err(|_| 503u16)?,
        (&Method::Post, "/api/action") => {
            if !exact(request, "Origin", &format!("http://{HOST}")) {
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

fn handle(mut request: Request, db: &mut Walkthrough, monitor: &mut Monitor) {
    let (status, mime, body) = match route(&mut request, db, monitor) {
        Ok((mime, body)) => (200, mime, body),
        Err(status) => (status, "text/plain", String::new()),
    };
    let mut packet = Vec::with_capacity(body.len() + 512);
    let policy = "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'none'";
    let response = Response::from_string(body)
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
    use std::{io::Write, net::TcpStream};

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
            handle(server.recv().unwrap(), &mut db, &mut Monitor::default());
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
