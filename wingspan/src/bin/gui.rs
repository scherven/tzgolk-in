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
                (human, random, flatmc:N, greedy3, mcts:..., policy:...;
                separate with | when a spec has options)  [random,random,random,random]
  --seed N      [random]
  --sets S      card sets of the first game: all | core   [all]
  --nets DIRS   comma-separated files or folders searched for trained nets
                (*.safetensors; the newest 40) to offer as opponents and
                advisors   [data/experiments,data/runs,data/bench]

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

/// Seat specs: separated by `|` when there is one (agent specs with options
/// contain commas), else by commas.
fn parse_specs(s: &str) -> Vec<String> {
    let sep = if s.contains('|') { '|' } else { ',' };
    s.split(sep).map(|x| x.trim().to_string()).collect()
}

fn respond_err(s: &mut TcpStream, e: String) {
    respond(s, 400, "application/json", J::obj().set("error", e).to_string().as_bytes());
}

/// Trained nets under `roots` (files or folders, searched 8 levels deep):
/// (label, path), newest first, at most 40. The label is the path below the
/// root, without a trailing `net.safetensors`.
fn find_nets(roots: &[String]) -> Vec<(String, String)> {
    fn walk(dir: &Path, depth: u32, out: &mut Vec<(std::time::SystemTime, std::path::PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if depth < 8 {
                    walk(&p, depth + 1, out);
                }
            } else if p.extension().map_or(false, |x| x == "safetensors") {
                let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                out.push((t, p));
            }
        }
    }
    let mut found = Vec::new();
    for r in roots {
        let root = Path::new(r);
        let mut v = Vec::new();
        if root.is_file() {
            let t = root.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
            v.push((t, root.to_path_buf()));
        } else {
            walk(root, 0, &mut v);
        }
        for (t, p) in v {
            let base = if root.is_file() { root.parent().unwrap_or(root) } else { root };
            let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().into_owned();
            let rel = rel.strip_suffix("/net.safetensors").or_else(|| rel.strip_suffix(".safetensors")).unwrap_or(&rel).to_string();
            let top = root.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            let label = if root.is_file() { rel } else { format!("{top}/{rel}") };
            let abs = std::fs::canonicalize(&p).unwrap_or(p);
            found.push((t, label, abs.to_string_lossy().into_owned()));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.dedup_by(|a, b| a.2 == b.2);
    found.into_iter().take(40).map(|(_, l, p)| (l, p)).collect()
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
        ("GET", "/ranks") | ("GET", "/ranks.html") | ("GET", "/ranks.json") => {
            // The bird ranking list (web/ranks.html) and its data, written by
            // `tools/bird_rank.py page`; both read from disk on each request.
            let root = Path::new(env!("CARGO_MANIFEST_DIR"));
            let (f, ctype) = if req.path == "/ranks.json" {
                (root.join("data/birdrank/ranks.json"), "application/json")
            } else {
                (root.join("web/ranks.html"), "text/html; charset=utf-8")
            };
            match std::fs::read(&f) {
                Ok(b) => respond(&mut s, 200, ctype, &b),
                Err(_) => respond(&mut s, 404, "text/plain", b"not made yet: python3 tools/bird_rank.py page"),
            }
            return;
        }
        ("GET", "/api/birdrank") => {
            // Written by tools/bird_rank.py (one file per card-set combination);
            // read each time so a rerun shows up on reload. Falls back to the
            // all-expansions rating when the game's sets have none.
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/birdrank/by-sets");
            let sets = q("sets").filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_lowercase() || c == '+' || c == '-'));
            let body = sets
                .and_then(|v| std::fs::read(dir.join(format!("{v}.json"))).ok())
                .or_else(|| std::fs::read(dir.join("all.json")).ok())
                .unwrap_or_else(|| b"{}".to_vec());
            respond(&mut s, 200, "application/json", &body);
            return;
        }
        ("GET", "/api/state") => {
            let at = q("at").and_then(|v| v.parse::<usize>().ok());
            let as_seat = q("as").and_then(|v| if v == "mover" { Some(255) } else { v.parse::<u8>().ok() }).map(wingspan::ids::Seat);
            Ok(lock(&g).snapshot_at(reveal, at, as_seat))
        }
        ("GET", "/api/advice") => {
            let spec = q("spec").unwrap_or_default();
            let sims = num("sims", 400).clamp(1, 20_000) as u32;
            match lock(&g).advise(&spec, sims, reveal) {
                Ok(j) => Ok(j),
                Err(e) => Err((400, e)),
            }
        }
        ("POST", "/api/new") => {
            let specs = parse_specs(&q("seats").unwrap_or_else(|| "human,random,random,random".into()));
            let seed = q("seed").and_then(|v| v.parse().ok()).unwrap_or_else(random_seed);
            let sets = match wingspan::agent::parse_sets(&q("sets").unwrap_or_else(|| "all".into())) {
                Ok(m) => m,
                Err(e) => return respond_err(&mut s, e),
            };
            match Session::with_sets(&specs, seed, sets) {
                Ok(mut ses) => {
                    ses.audit = q("audit").as_deref() == Some("1");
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
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let roots: Vec<String> = match get("--nets") {
        Some(v) => v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        None => ["experiments", "runs", "bench"].iter().map(|d| data.join(d).to_string_lossy().into_owned()).collect(),
    };
    let nets = find_nets(&roots);
    println!("gui: {} trained nets found", nets.len());
    wingspan::ui::agent::set_nets(nets);
    let sets = wingspan::agent::parse_sets(&get("--sets").unwrap_or_else(|| "all".into())).unwrap_or_else(|e| {
        eprintln!("gui: {e}");
        std::process::exit(2)
    });
    let ses = Session::with_sets(&specs, seed, sets).unwrap_or_else(|e| {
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
