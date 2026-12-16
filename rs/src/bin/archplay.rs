//! Plays for the Architecture restart test (docs/ARCH-RESTART.md): one
//! candidate seat against three baselines, and what that seat did with the track.
//!
//!     archplay --candidate SPEC --baseline SPEC --out FILE.jsonl
//!              (--blocks N [--seed S] | --starts A.bin,B.bin --per-cell N)
//!              [--concurrency 32]
//!
//! --blocks: whole games from the setup; a block is one deal played with the
//! candidate in each of the four seats. --starts: one game from each of the
//! first N positions of each file (bin/archstarts), the candidate in the seat
//! that had just reached the level. Play is at the full budget without noise.
//!
//! One JSON line per game: cell, i (deal or position), seat, centred (score
//! minus the table's mean), score, win, the day the seat is first seen at
//! Architecture 1/2/3 (99: never), buildings, and how many of the three baseline seats held
//! Architecture 3 by day 17 (others3). Lines already in FILE are not
//! replayed, so it can be stopped and started again.

use std::collections::HashSet;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use rand::SeedableRng;
use tzolkin::ids::*;
use tzolkin::record::{self, interrupt, play_from, play_game, read_record, Agent, AgentSpec, Exploration, GameConfig, RECORD_BYTES};

struct Job {
    cell: String,
    i: u64,
    seat: usize,
    start: Option<[u8; RECORD_BYTES]>,
}

fn key(cell: &str, i: u64, seat: usize) -> String {
    format!("{{\"cell\":\"{cell}\",\"i\":{i},\"seat\":{seat},")
}

fn main() {
    record::reject_unknown_flags(&["--candidate", "--baseline", "--out", "--blocks", "--seed", "--starts", "--per-cell", "--concurrency"]).unwrap_or_else(|e| panic!("{e}"));
    let argv: Vec<String> = std::env::args().collect();
    let get = |k: &str| argv.iter().position(|a| a == k).and_then(|i| argv.get(i + 1)).cloned();
    let num = |k: &str, d: u64| get(k).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{k} needs a number")));
    let out = get("--out").expect("--out");
    let conc = num("--concurrency", 32) as usize;

    let mut jobs: Vec<Job> = Vec::new();
    if let Some(files) = get("--starts") {
        for f in files.split(',') {
            let b = std::fs::read(f).unwrap_or_else(|e| panic!("{f}: {e}"));
            let cell = std::path::Path::new(f).file_stem().unwrap().to_string_lossy().to_string();
            for (i, c) in b.chunks_exact(RECORD_BYTES).take(num("--per-cell", 100) as usize).enumerate() {
                let r: [u8; RECORD_BYTES] = c.try_into().unwrap();
                assert_eq!(read_record(&r).rules_version, tzolkin::RULES_VERSION, "{f}: other rules");
                jobs.push(Job { cell: cell.clone(), i: i as u64, seat: (r[339] >> 4) as usize, start: Some(r) });
            }
        }
    } else {
        for i in 0..num("--blocks", 100) {
            for seat in 0..4 {
                jobs.push(Job { cell: "setup".into(), i: num("--seed", 5_000_000) + i, seat, start: None });
            }
        }
    }
    // A line cut short by a kill has no closing brace and is played again.
    let old = std::fs::read_to_string(&out).unwrap_or_default();
    let good: Vec<&str> = old.lines().filter(|l| l.ends_with('}')).collect();
    let have: HashSet<String> = good.iter().map(|l| l[..l.find("\"centred\"").expect("not archplay's file")].to_string()).collect();
    let mut text = good.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    record::atomic_write(std::path::Path::new(&out), text.as_bytes()).expect("--out");
    jobs.retain(|j| !have.contains(&key(&j.cell, j.i, j.seat)));
    if jobs.is_empty() {
        return;
    }

    let mut specs = [get("--candidate").expect("--candidate"), get("--baseline").expect("--baseline")].map(|s| {
        // Recording is how the seat's progress is seen; the noise is off.
        let mut a = AgentSpec::parse(&s, true).unwrap_or_else(|e| panic!("{s}: {e}"));
        a.set_exploration(Exploration::Off);
        a
    });
    for s in &mut specs {
        if s.batchable() {
            s.enable_batching(conc.min(256), Duration::from_micros(200), 2);
        }
    }
    interrupt::install();
    let file = Mutex::new(std::fs::OpenOptions::new().append(true).open(&out).unwrap());
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let cfg = GameConfig::evaluation();
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..conc.min(jobs.len()))
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(4 << 20)
                    .spawn_scoped(sc, || {
                        let (c, b) = (specs[0].instance(), specs[1].instance());
                        while !interrupt::stopping() {
                            let Some(j) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                            let agents: [&dyn Agent; 4] = std::array::from_fn(|s| if s == j.seat { c.as_ref() } else { b.as_ref() });
                            let mut rng = rand::rngs::StdRng::seed_from_u64(j.i.wrapping_mul(0x9E37_79B9) ^ j.seat as u64);
                            let r = match &j.start {
                                Some(x) => play_from(j.i, read_record(x).state, true, &agents, &cfg, &mut rng),
                                None => play_game(j.i, &agents, &cfg, &mut rng),
                            };
                            assert!(!r.aborted, "game did not finish: {} {}", j.cell, j.i);
                            let p = PlayerId(j.seat as u8);
                            let (mut first, mut builds) = ([99u8; 3], 0);
                            for n in &r.nodes {
                                for l in 1..=3 {
                                    if n.state.level(p, Science::Architecture) >= l {
                                        first[l as usize - 1] = first[l as usize - 1].min(n.state.day);
                                    }
                                }
                                builds = builds.max(n.state.players[j.seat].buildings.count_ones());
                            }
                            let others3 = PlayerId::ALL
                                .iter()
                                .filter(|&&q| q != p && r.nodes.iter().any(|n| n.state.day <= 17 && n.state.level(q, Science::Architecture) >= 3))
                                .count();
                            let mean = r.scores.iter().map(|&s| s as f64).sum::<f64>() / 4.0;
                            let line = format!(
                                "{}\"centred\":{:.2},\"score\":{},\"win\":{:.3},\"a1\":{},\"a2\":{},\"a3\":{},\"builds\":{builds},\"others3\":{others3}}}\n",
                                key(&j.cell, j.i, j.seat), r.scores[j.seat] as f64 - mean, r.scores[j.seat], r.win_share[j.seat], first[0], first[1], first[2]
                            );
                            file.lock().unwrap().write_all(line.as_bytes()).expect("write");
                            let k = done.fetch_add(1, Ordering::Relaxed) + 1;
                            if k % 50 == 0 {
                                eprintln!("  {k}/{} games", jobs.len());
                            }
                        }
                    })
                    .unwrap()
            })
            .collect();
        for h in hs {
            h.join().expect("a game thread died");
        }
        for s in &specs {
            s.shutdown();
        }
    });
    if interrupt::stopping() {
        std::process::exit(130);
    }
}
