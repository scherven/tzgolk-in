//! Self-play's optional modes (`--value-only`, `--full-by-kind`,
//! `--skip-confident`, `--opponent`, `--policy-target`, `--fixed-seed`): tiny
//! runs of the real binary, checked through the records it writes.

use std::path::{Path, PathBuf};
use std::process::Command;
use wingspan::record::{self, OFF_POL_N, POL_CAP, RECORD_SIZE};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wingspan-selfplay-modes-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Run selfplay with a small fixed configuration plus `extra`; returns (ok, stderr).
fn run(out: &Path, extra: &[&str]) -> (bool, String) {
    let mut args: Vec<String> = ["--agent", "mcts:4:rollout", "--players", "2", "--sets", "core", "--threads", "1", "--seed", "3", "--fixed-seed"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    args.push("--out".into());
    args.push(out.display().to_string());
    args.extend(extra.iter().map(|s| s.to_string()));
    let o = Command::new(env!("CARGO_BIN_EXE_selfplay")).args(&args).output().expect("run selfplay");
    (o.status.success(), String::from_utf8_lossy(&o.stderr).into_owned())
}

struct Rec {
    uid: u64,
    n_in_game: u16,
    mover: u8,
    n_pol: u16,
    sims: u16,
    pol_n: Vec<u16>,
}

fn records(dir: &Path) -> Vec<Rec> {
    let mut v = Vec::new();
    for p in record::shards(dir) {
        let b = std::fs::read(&p).unwrap();
        assert_eq!(b.len() % RECORD_SIZE, 0);
        for r in b.chunks(RECORD_SIZE) {
            let h = record::head(r);
            let u16_at = |o: usize| u16::from_le_bytes([r[o], r[o + 1]]);
            v.push(Rec {
                uid: h.uid,
                n_in_game: h.n_in_game,
                mover: r[21],
                n_pol: u16_at(24),
                sims: u16_at(26),
                pol_n: (0..POL_CAP).map(|i| u16_at(OFF_POL_N + 2 * i)).collect(),
            });
        }
    }
    v
}

fn games(recs: &[Rec]) -> std::collections::BTreeMap<u64, Vec<&Rec>> {
    let mut m = std::collections::BTreeMap::new();
    for r in recs {
        m.entry(r.uid).or_insert_with(Vec::new).push(r);
    }
    m
}

fn run_json(dir: &Path) -> String {
    let p = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("run-"))
        .expect("run json");
    std::fs::read_to_string(p).unwrap()
}

#[test]
fn value_only_records_k_per_game_with_no_policy_mass() {
    let d = scratch("vo");
    let (ok, err) = run(&d, &["--games", "3", "--value-only", "4", "--full-prob", "0", "--fast-sims", "4"]);
    assert!(ok, "{err}");
    let recs = records(&d);
    let g = games(&recs);
    assert_eq!(g.len(), 3);
    for (uid, rs) in &g {
        assert_eq!(rs.len(), 4, "game {uid:#x}: K records");
        for r in rs {
            assert_eq!(r.n_in_game, 4);
            assert_eq!(r.sims, 0, "value-only records carry sims 0");
            assert!(r.n_pol >= 2, "only non-forced decisions are chosen");
            assert_eq!(r.pol_n.iter().map(|&x| x as u32).sum::<u32>(), 0, "no policy mass");
        }
    }
    let j = run_json(&d);
    assert!(j.contains("\"value_only\":4"), "{j}");
    // Deterministic from the game seed.
    let d2 = scratch("vo2");
    assert!(run(&d2, &["--games", "3", "--value-only", "4", "--full-prob", "0", "--fast-sims", "4"]).0);
    let cat = |d: &Path| record::shards(d).iter().flat_map(|p| std::fs::read(p).unwrap()).collect::<Vec<u8>>();
    assert_eq!(cat(&d), cat(&d2));
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&d2);
}

#[test]
fn default_records_have_policy_mass_equal_to_sims() {
    let d = scratch("default");
    let (ok, err) = run(&d, &["--games", "2"]);
    assert!(ok, "{err}");
    let recs = records(&d);
    assert!(!recs.is_empty());
    for r in &recs {
        assert_eq!(r.sims, 4);
        let mass: u32 = r.pol_n.iter().map(|&x| x as u32).sum();
        assert!(mass >= 1 && mass <= 4, "visits {mass}");
    }
    let j = run_json(&d);
    for k in ["\"value_only\":null", "\"full_by_kind\":false", "\"skip_confident\":null", "\"opponent\":null", "\"policy_target\":\"visits\""] {
        assert!(j.contains(k), "{k} not in {j}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// `reuse=1`: most records carry visits on top of their sims (mass >= sims - 1
/// always), records stay whole, and a seed reproduces its game even when other
/// games were played before it by the same thread (no tree leaks across games).
#[test]
fn reuse_carries_visits_within_a_game_only() {
    let (d, d2) = (scratch("reuse"), scratch("reuse2"));
    let flags = ["--agent", "mcts:16:rollout,reuse=1", "--full-prob", "0.5"];
    // A later --agent does not override the default one: build the command here.
    let sp = |out: &Path, games: &str, extra: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_selfplay"))
            .args(["--players", "3", "--sets", "core", "--threads", "1", "--seed", "3", "--fixed-seed", "--games", games, "--out"])
            .arg(out)
            .args(flags)
            .args(extra)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stderr).into_owned()
    };
    sp(&d, "3", &[]);
    let recs = records(&d);
    let mass = |r: &Rec| r.pol_n.iter().map(|&x| x as u32).sum::<u32>();
    assert!(recs.iter().all(|r| mass(r) + 1 >= r.sims as u32));
    let carried = recs.iter().filter(|r| mass(r) > r.sims as u32).count();
    assert!(carried * 4 > recs.len(), "{carried} of {} records carried visits", recs.len());
    // Every game replays alone to the bytes it had in the shared run.
    let mut all = Vec::new();
    for p in record::shards(&d) {
        all.extend(std::fs::read(p).unwrap());
    }
    std::fs::create_dir_all(&d2).unwrap();
    let mut at = 0;
    while at < all.len() {
        let h = record::head(&all[at..at + RECORD_SIZE]);
        let len = h.n_in_game as usize * RECORD_SIZE;
        let f = d2.join(format!("{:x}.bin", h.uid));
        let o = Command::new(env!("CARGO_BIN_EXE_selfplay"))
            .args(["--replay", &format!("{:x}", h.uid), "--players", "3", "--sets", "core", "--dump"])
            .arg(&f)
            .args(flags)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success(), "{err}");
        assert!(!err.contains(" 0 reused"), "{err}");
        assert!(std::fs::read(&f).unwrap() == all[at..at + len], "game {:#x} differs when replayed alone", h.uid);
        at += len;
    }
    for x in [&d, &d2] {
        let _ = std::fs::remove_dir_all(x);
    }
}

#[test]
fn full_by_kind_and_skip_confident() {
    // Rollout priors are uniform (1/k): skipping above 0.4 drops exactly the
    // two-way decisions (k = 1 never reaches a search: the engine applies it).
    let d = scratch("i6");
    let (ok, err) = run(&d, &["--games", "2", "--full-by-kind", "--full-prob-minor", "0.2", "--skip-confident", "0.4"]);
    assert!(ok, "{err}");
    let recs = records(&d);
    assert!(!recs.is_empty());
    assert!(recs.iter().all(|r| r.n_pol >= 3), "a two-way decision was recorded");
    assert!(err.contains("--skip-confident left") && !err.contains("--skip-confident left 0 "), "{err}");
    let j = run_json(&d);
    assert!(j.contains("\"full_by_kind\":true") && j.contains("\"full_prob_minor\":0.2") && j.contains("\"skip_confident\":0.4"), "{j}");
    // --full-prob-minor alone is refused.
    let (ok, _) = run(&scratch("i6bad"), &["--games", "1", "--full-prob-minor", "0.2"]);
    assert!(!ok);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn opponent_seats_are_not_recorded() {
    // Two players, opponent every game: one seat (players - 1) is the opponent,
    // so each game's records all come from one mover.
    let d = scratch("opp");
    let (ok, err) = run(&d, &["--games", "3", "--opponent", "greedy3", "--opponent-prob", "1"]);
    assert!(ok, "{err}");
    let recs = records(&d);
    let g = games(&recs);
    assert_eq!(g.len(), 3);
    for (uid, rs) in &g {
        let movers: std::collections::BTreeSet<u8> = rs.iter().map(|r| r.mover).collect();
        assert_eq!(movers.len(), 1, "game {uid:#x}: movers {movers:?}");
    }
    let j = run_json(&d);
    assert!(j.contains("\"opponent\":\"greedy3\"") && j.contains("\"opponent_prob\":1"), "{j}");
    let (ok, _) = run(&scratch("oppbad"), &["--games", "1", "--opponent", "greedy3"]);
    assert!(!ok, "--opponent without --opponent-prob is refused");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn policy_target_improved_records_policy_mass() {
    let d = scratch("imp");
    let (ok, err) = run(&d, &["--games", "2", "--policy-target", "improved"]);
    assert!(ok, "{err}");
    let recs = records(&d);
    assert!(!recs.is_empty());
    for r in &recs {
        assert!(r.pol_n.iter().map(|&x| x as u32).sum::<u32>() > 0, "improved target has policy mass");
    }
    let _ = std::fs::remove_dir_all(&d);
    let (ok, _) = run(&scratch("bad"), &["--games", "1", "--policy-target", "nope"]);
    assert!(!ok);
}

#[test]
fn pseudo_visits_sum_to_sims() {
    assert_eq!(record::pseudo_visits(&[0.5, 0.25, 0.25], 8), vec![4, 2, 2]);
    assert_eq!(record::pseudo_visits(&[1.0, 1.0, 1.0], 10).iter().sum::<u32>(), 10);
    assert_eq!(record::pseudo_visits(&[0.0, 0.0], 10), vec![0, 0]);
    assert_eq!(record::pseudo_visits(&[0.6, f32::NAN, 0.4], 5), vec![3, 0, 2]);
    let p = [0.07f32, 0.13, 0.31, 0.49];
    for sims in [1u32, 7, 64, 800] {
        let v = record::pseudo_visits(&p, sims);
        assert_eq!(v.iter().sum::<u32>(), sims);
        for (x, q) in v.iter().zip(p.iter()) {
            assert!((*x as f64 - *q as f64 * sims as f64).abs() < 1.0 + 1e-9);
        }
    }
}
