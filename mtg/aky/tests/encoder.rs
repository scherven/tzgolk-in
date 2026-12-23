//! W2's acceptance: the encoder gives phase's bytes. The large run is
//! `aky-play check encoder --games 2000`, once as it is and once with
//! MTG_COMBAT_OBS=1 (a run reads the variable once, so it needs two), and the same
//! with `--styles 1 --any-deck 1 --bend 1` for other players, decks and positions.
#![recursion_limit = "1024"]

use mtg_ai::encoder::Encoder;
use mtg_aky::encode::Decision;
use mtg_aky::support::{dropped_numbers, test_file, Golden};

/// Every line of `tests/golden/encoder.jsonl` (made by `aky-play check golden`, without
/// MTG_COMBAT_OBS). Needs MTG_FORMAT=set:FDN and the card data: the vocabulary is
/// the format's. Every byte equal, and the file has what is rare in it. The file isn't in
/// git (data files, `*.jsonl`, are ignored, and its decks are from the human deck data):
/// make it first; the same games give the same file.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn golden_decisions_encode_to_phases_bytes() {
    assert!(!mtg_ai::play::combat_obs(), "the file is made without MTG_COMBAT_OBS");
    let text = std::fs::read_to_string(test_file("golden/encoder.jsonl")).expect("tests/golden/encoder.jsonl");
    let (mut wrong, mut n) = (Vec::new(), 0);
    let (mut steps, mut advised, mut struck, mut numbers, mut kinds) = (0, 0, 0, 0, std::collections::BTreeSet::new());
    for (k, line) in text.lines().enumerate() {
        let g: Golden = serde_json::from_str(line).unwrap_or_else(|e| panic!("line {}: {e}", k + 1));
        let bad = g.check().unwrap_or_else(|e| vec![e]);
        if !bad.is_empty() {
            wrong.push(format!("line {}, {:?}: {}", k + 1, g.view.ask.waiting, bad.join(", ")));
        }
        n += 1;
        steps += usize::from(!g.steps.is_empty());
        advised += usize::from(g.advice.iter().any(Option::is_some));
        struck += usize::from(!g.struck.is_empty());
        numbers += g.decision().map_or(0, |d| dropped_numbers(&d));
        kinds.insert(g.view.ask.waiting);
    }
    assert!(wrong.is_empty(), "{} of {n} differ\n{}", wrong.len(), wrong.join("\n"));
    assert!(n >= 200 && steps >= 20 && advised >= 20 && struck >= 10 && numbers >= 3 && kinds.len() >= 15, "{n} {steps} {advised} {struck} {numbers} {kinds:?}");
}

/// Forty new games of players who do what the usual ones don't, with decks of any cards,
/// every decision changed at random and compared as well: what the golden games don't
/// show (`bend.rs`). With and without the bytes of MTG_COMBAT_OBS.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn changed_positions_encode_to_phases_bytes() {
    for combat_obs in [false, true] {
        let mut run = std::process::Command::new(env!("CARGO_BIN_EXE_aky-play"));
        run.args(["check", "encoder", "--games", "40", "--seed", "300000", "--styles", "1", "--any-deck", "1", "--bend", "1"]);
        run.args(["--threads", &std::env::var("RUST_TEST_THREADS").unwrap_or("2".into())]);
        run.env_remove("MTG_COMBAT_OBS").envs(combat_obs.then_some(("MTG_COMBAT_OBS", "1")));
        let out = run.output().expect("aky-play runs");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{text}\n{}", String::from_utf8_lossy(&out.stderr));
        let counts: serde_json::Value = serde_json::from_str(text.lines().next().expect("counts")).expect("JSON");
        let n = |name: &str| counts[name].as_u64().expect("a count");
        assert_eq!(counts["combat_obs"], combat_obs);
        assert!(n("bent") > 2000 && n("as_in_game") > 500 && n("judged") > 100, "{} {} {}", n("bent"), n("as_in_game"), n("judged"));
        // Byte 2 is always 1; those of the fights at rest are 0 in a small run.
        let still = counts["seen_bent"]["never_varied"]["obs"].as_str().expect("places").split(' ').count();
        assert!(still < 120, "{still} bytes of the observation had one value only");
    }
}

/// The network's shape is `mtg-play`'s, so its nets load.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn the_spec_is_phases_but_for_the_rules_version() {
    let (ours, theirs) = (Decision::spec(), mtg_ai::play::PlayDecision::spec());
    assert_ne!(ours.rules_version, theirs.rules_version);
    let same = selfplay::game::Spec { rules_version: theirs.rules_version, ..ours };
    assert_eq!(format!("{:?}", same.to_json()), format!("{:?}", theirs.to_json()));
}
