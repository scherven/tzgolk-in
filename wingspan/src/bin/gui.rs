//! `gui` -- Wingspan in your browser: watch agents play, or play a seat.
//!
//! The engine behind `web/gui.html`, as JSON over a loopback socket (the same
//! approach as rs/'s Tzolk'in Lab): plain `std::net`, one thread per request,
//! no dependencies. It listens on 127.0.0.1 only. See README-GUI.md.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};

use wingspan::ui::json::J;
use wingspan::ui::session::{cards_json, Session};

const HELP: &str = "\
gui -- Wingspan in your browser

USAGE
  cargo run --release --bin gui -- [--port N] [--open] [--seats SPECS] [--seed N]

  Then open http://127.0.0.1:8790 (or pass --open).

OPTIONS
  --port N      [8790]
  --open        open the page in the default browser
  --seats SPECS comma-separated agent per seat, 2-5 of them
                (human, random, flatmc:N)  [random,random,random,random]
  --seed N      [random]

  Seats, seed and player count can all be changed from the page.
";

type Shared = Arc<Mutex<Session>>;

struct Req {
    method: String,
    path: String,
    query: HashMap<String, String>,
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read_req(s: &mut TcpStream) -> Option<Req> {
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 {
            break;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    // Parameters travel in the query string; drain any body anyway.
    let mut body = vec![0u8; len.min(1 << 16)];
    let _ = r.read_exact(&mut body);
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    let query = q
        .split('&')
        .filter(|kv| !kv.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (pct_decode(k), pct_decode(v))
        })
        .collect();
    Some(Req { method, path: path.to_string(), query })
}

fn respond(s: &mut TcpStream, status: u16, ctype: &str, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

fn page() -> Vec<u8> {
    // Read from disk when it is there, so the page can be edited with the
    // server running; the copy compiled in is the fallback.
    let disk = Path::new(env!("CARGO_MANIFEST_DIR")).join("web/gui.html");
    std::fs::read(disk).unwrap_or_else(|_| include_bytes!("../../web/gui.html").to_vec())
}

fn lock(g: &Shared) -> MutexGuard<'_, Session> {
    // A panic inside the engine poisons the lock; keep serving the last state.
    g.lock().unwrap_or_else(|e| e.into_inner())
}

fn random_seed() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (t.as_nanos() as u64) % 1_000_000
}

fn parse_specs(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).collect()
}

fn handle(mut s: TcpStream, g: Shared) {
    let Some(req) = read_req(&mut s) else { return };
    let q = |k: &str| req.query.get(k).cloned();
    let reveal = q("reveal").as_deref() == Some("1");
    let num = |k: &str, d: usize| q(k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(d);
    let result: Result<J, (u16, String)> = match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") | ("GET", "/gui.html") => {
            respond(&mut s, 200, "text/html; charset=utf-8", &page());
            return;
        }
        ("GET", "/api/cards") => Ok(cards_json()),
        ("GET", "/api/state") => Ok(lock(&g).snapshot(reveal)),
        ("POST", "/api/new") => {
            let specs = parse_specs(&q("seats").unwrap_or_else(|| "human,random,random,random".into()));
            let seed = q("seed").and_then(|v| v.parse().ok()).unwrap_or_else(random_seed);
            match Session::new(&specs, seed) {
                Ok(ses) => {
                    let mut l = lock(&g);
                    *l = ses;
                    Ok(l.snapshot(reveal))
                }
                Err(e) => Err((400, e)),
            }
        }
        ("POST", "/api/apply") => {
            let mut l = lock(&g);
            match q("i").and_then(|v| v.parse::<usize>().ok()) {
                None => Err((400, "missing ?i=".into())),
                Some(i) => match l.apply(i) {
                    Ok(()) => Ok(l.snapshot(reveal)),
                    Err(e) => Err((400, e)),
                },
            }
        }
        ("POST", "/api/step") => {
            let mut l = lock(&g);
            let moved = l.agent_step();
            Ok(l.snapshot(reveal).set("moved", moved))
        }
        ("POST", "/api/run") => {
            let mut l = lock(&g);
            let k = l.run(num("max", 100_000));
            Ok(l.snapshot(reveal).set("moved", k > 0))
        }
        ("POST", "/api/undo") => {
            let mut l = lock(&g);
            let to_human = q("to").as_deref() == Some("human");
            let ok = l.undo(to_human);
            Ok(l.snapshot(reveal).set("moved", ok))
        }
        ("POST", "/api/seat") => {
            let mut l = lock(&g);
            match l.set_seat(num("p", 99), &q("spec").unwrap_or_default()) {
                Ok(()) => Ok(l.snapshot(reveal)),
                Err(e) => Err((400, e)),
            }
        }
        _ => Err((404, format!("no route {} {}", req.method, req.path))),
    };
    let (status, body) = match result {
        Ok(j) => (200, j),
        Err((c, m)) => (c, J::obj().set("error", m)),
    };
    respond(&mut s, status, "application/json", body.to_string().as_bytes());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{HELP}");
        return;
    }
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let port: u16 = get("--port").and_then(|v| v.parse().ok()).unwrap_or(8790);
    let seed: u64 = get("--seed").and_then(|v| v.parse().ok()).unwrap_or_else(random_seed);
    let specs = parse_specs(&get("--seats").unwrap_or_else(|| "random,random,random,random".into()));
    let ses = Session::new(&specs, seed).unwrap_or_else(|e| {
        eprintln!("gui: {e}");
        std::process::exit(2)
    });
    let g: Shared = Arc::new(Mutex::new(ses));
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).unwrap_or_else(|e| {
        eprintln!("gui: cannot listen on {addr}: {e}");
        std::process::exit(1)
    });
    let url = format!("http://{addr}");
    println!("Wingspan GUI on {url}   (ctrl-c to stop)");
    if args.iter().any(|a| a == "--open") {
        let _ = Command::new("open").arg(&url).spawn();
    }
    for st in listener.incoming().flatten() {
        let g = g.clone();
        std::thread::spawn(move || {
            // Engine panics (a rules bug) must not kill the server.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(st, g)));
        });
    }
}
