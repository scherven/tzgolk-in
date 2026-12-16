//! `brass-gui`: watch, replay and question Brass agents in the browser.
//!
//!     cargo run --release --bin brass-gui -- [--port 8795] [--open]
//!
//! A JSON API on 127.0.0.1 only (plain std::net, one thread per request)
//! serving the page in `web/` (read from disk on each load, so it can be
//! edited while the server runs). See web/README.md.

use brass_ai::gui::{resolve_spec, view, Session};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

struct Req {
    method: String,
    path: String,
    q: HashMap<String, String>,
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                Ok(v) => {
                    out.push(v);
                    i += 2;
                }
                Err(_) => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read_req(s: &TcpStream) -> Option<Req> {
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).ok()?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let mut q = HashMap::new();
    for kv in query.split('&').chain(std::str::from_utf8(&body).unwrap_or("").split('&')) {
        if let Some((k, v)) = kv.split_once('=') {
            q.insert(pct_decode(k), pct_decode(v));
        }
    }
    Some(Req { method, path: path.to_string(), q })
}

fn respond(mut s: &TcpStream, code: u16, ctype: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        if code == 200 { "OK" } else { "Error" },
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

/// Trained nets, newest first: every run's latest net plus a few earlier ones.
fn find_nets() -> Vec<Value> {
    let runs = Path::new(ROOT).join("../data.nosync/runs");
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(&runs) else { return out };
    let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("nets").is_dir()).collect();
    dirs.sort();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d.join("nets")) else { continue };
        let mut nets: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "safetensors")).collect();
        nets.sort();
        let players = std::fs::read_to_string(d.join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|c| c["players"].as_u64())
            .unwrap_or(0);
        let run = d.file_name().unwrap().to_string_lossy().to_string();
        // The newest net (symbolic: resolved when used, as runs prune), then
        // about five evenly spaced nets that the run keeps (every 10th).
        if let Some(last) = nets.last() {
            let it = last.file_stem().unwrap().to_string_lossy().to_string();
            let p = d.canonicalize().unwrap_or(d.clone()).join("nets/latest");
            out.push(json!({"run": run, "iter": it, "players": players, "latest": true, "path": p.to_string_lossy()}));
        }
        let kept: Vec<&PathBuf> = nets
            .iter()
            .filter(|p| p.file_stem().and_then(|s| s.to_str()).and_then(|s| s[1..].parse::<u64>().ok()).is_some_and(|i| i % 10 == 0))
            .collect();
        let k = kept.len();
        let mut picks: Vec<usize> = (1..=5).map(|j| j * k / 5).filter(|&i| i >= 1).map(|i| i - 1).collect();
        picks.dedup();
        for &i in picks.iter().rev() {
            let p = kept[i].canonicalize().unwrap_or(kept[i].clone());
            let it = kept[i].file_stem().unwrap().to_string_lossy().to_string();
            out.push(json!({"run": run, "iter": it, "players": players, "latest": false, "path": p.to_string_lossy()}));
        }
    }
    out
}

/// Games recorded by the BrassZero bridge (`bridge.py --record`).
fn replays() -> Vec<Value> {
    let p = Path::new(ROOT).join("../data.nosync/xbench/replays.jsonl");
    std::fs::read_to_string(p).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn hide_mask(sess: &Session, q: &HashMap<String, String>) -> Vec<bool> {
    // hide=0,2 hides those seats' hands
    let mut h = vec![false; sess.n as usize];
    if let Some(v) = q.get("hide") {
        for x in v.split(',').filter_map(|x| x.parse::<usize>().ok()) {
            if x < h.len() {
                h[x] = true;
            }
        }
    }
    h
}

fn api(req: &Req, shared: &Mutex<Option<Session>>) -> Result<Value, String> {
    let q = &req.q;
    let num = |k: &str| q.get(k).and_then(|v| v.parse::<u64>().ok());
    if req.path == "/api/static" {
        return Ok(view::static_json());
    }
    if req.path == "/api/nets" {
        return Ok(json!({"nets": find_nets()}));
    }
    if req.path == "/api/replays" {
        let rows: Vec<Value> = replays().into_iter().enumerate()
            .map(|(i, r)| json!({"i": i, "deal": r["deal"], "seats": r["seats"], "vp": r["vp"]}))
            .collect();
        return Ok(json!({"replays": rows}));
    }
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    brass::trace::enable(true);
    if req.path == "/api/new" {
        let n = num("n").unwrap_or(4) as u8;
        let deal = num("deal").unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 % 1_000_000);
        let seats: Vec<String> = q.get("seats").map(|s| s.split('|').map(|x| x.to_string()).collect()).unwrap_or_default();
        *guard = Some(Session::new(n, deal, seats)?);
    }
    if req.path == "/api/load" {
        let i = num("i").ok_or("i?")? as usize;
        let r = replays().into_iter().nth(i).ok_or("no such replay")?;
        let seats: Vec<String> = r["seats"].as_array().ok_or("seats")?.iter()
            .map(|s| s.as_str().unwrap_or("").trim_start_matches("ours:").to_string()).collect();
        let actions: Vec<u16> = r["actions"].as_array().ok_or("actions")?.iter().filter_map(|a| a.as_u64()).map(|a| a as u16).collect();
        let vp: Vec<i64> = r["vp"].as_array().ok_or("vp")?.iter().filter_map(|v| v.as_i64()).collect();
        *guard = Some(Session::replay(seats.len() as u8, r["deal"].as_u64().ok_or("deal")?, seats, &actions, &vp)?);
    }
    let sess = guard.as_mut().ok_or("no game yet")?;
    let pos = num("pos").map(|p| p as usize).unwrap_or(sess.len());
    let out = match req.path.as_str() {
        "/api/new" | "/api/load" | "/api/position" => json!({}),
        "/api/step" => json!({"moved": sess.step_agent()?}),
        "/api/run" => json!({"steps": sess.run(q.get("until").map(|s| s.as_str()).unwrap_or("end"), num("max").unwrap_or(5000) as usize)?}),
        "/api/play" => {
            sess.play_at(pos, num("action").ok_or("action?")? as u16)?;
            json!({})
        }
        "/api/main" => json!({"at": sess.restore_main()}),
        "/api/seats" => {
            let seats: Vec<String> = q.get("seats").ok_or("seats?")?.split('|').map(|x| x.to_string()).collect();
            if seats.len() != sess.n as usize {
                return Err("one spec per seat".into());
            }
            let seats: Vec<String> = seats.iter().map(|s| resolve_spec(s)).collect();
            for s in &seats {
                sess.seat(s)?;
            }
            sess.seats = seats;
            json!({})
        }
        "/api/think" => return Ok(sess.think_at(pos, q.get("advisor").ok_or("advisor?")?)?.to_json()),
        "/api/trace" => {
            let values = sess.trace(q.get("advisor").ok_or("advisor?")?)?;
            let vp: Vec<Vec<i32>> = sess.line.snaps.iter().map(|g| (0..g.s.n as usize).map(|p| g.s.players[p].vp).collect()).collect();
            return Ok(json!({"values": values, "vp": vp}));
        }
        "/api/log" => return Ok(sess.log_json()),
        "/api/check" => {
            let ids = |k: &str| -> Vec<u16> { q.get(k).map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default() };
            let base = num("base").ok_or("base?")? as u16;
            let n = num("n").unwrap_or(64).clamp(4, 1024) as usize;
            return sess.check(pos, q.get("advisor").ok_or("advisor?")?, base, &ids("actions"), n);
        }
        "/api/playout" => {
            let n = num("n").unwrap_or(128).clamp(4, 2048) as usize;
            return sess.playout(pos, q.get("advisor").ok_or("advisor?")?, n);
        }
        "/api/scan" => return sess.scan(q.get("advisor").ok_or("advisor?")?),
        p => return Err(format!("no endpoint {p}")),
    };
    // Mutations answer with the position asked for (default: the end).
    let pos = if req.path == "/api/position" { pos.min(sess.len()) } else { sess.len() };
    let mut v = sess.position_json(pos, &hide_mask(sess, q))?;
    v["result"] = out;
    v["branch"] = sess.log_json()["branch"].clone();
    Ok(v)
}

fn serve_file(s: &TcpStream, path: &str) {
    let rel = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    if rel.contains("..") {
        return respond(s, 404, "text/plain", b"no");
    }
    let file = Path::new(ROOT).join("web").join(rel);
    let ctype = match file.extension().and_then(|x| x.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    };
    match std::fs::read(&file) {
        Ok(b) => respond(s, 200, ctype, &b),
        Err(_) => respond(s, 404, "text/plain", b"not found"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("brass-gui [--port 8795] [--open]: open http://127.0.0.1:PORT");
        return;
    }
    let port: u16 = args.iter().position(|a| a == "--port").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(8795);
    let shared: Arc<Mutex<Option<Session>>> = Arc::new(Mutex::new(None));
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| {
        eprintln!("cannot listen on port {port}: {e}");
        std::process::exit(1);
    });
    let url = format!("http://127.0.0.1:{port}");
    println!("brass-gui: {url}");
    if args.iter().any(|a| a == "--open") {
        let _ = std::process::Command::new("open").arg(&url).spawn();
    }
    for stream in listener.incoming().flatten() {
        let shared = shared.clone();
        std::thread::spawn(move || {
            let Some(req) = read_req(&stream) else { return };
            if req.path.starts_with("/api/") {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| api(&req, &shared)));
                let (code, body) = match r {
                    Ok(Ok(v)) => (200, v),
                    Ok(Err(e)) => (400, json!({"error": e})),
                    Err(_) => (500, json!({"error": "the server panicked on this request (see its terminal)"})),
                };
                respond(&stream, code, "application/json", body.to_string().as_bytes());
            } else if req.method == "GET" {
                serve_file(&stream, &req.path);
            }
        });
    }
}
