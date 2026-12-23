//! W2's acceptance: the encoder gives phase's bytes. The large run is
//! `aky-play check encoder --games 2000`, once as it is and once with
//! MTG_COMBAT_OBS=1 (a run reads the variable once, so it needs two).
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

/// The network's shape is `mtg-play`'s, so its nets load.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn the_spec_is_phases_but_for_the_rules_version() {
    let (ours, theirs) = (Decision::spec(), mtg_ai::play::PlayDecision::spec());
    assert_ne!(ours.rules_version, theirs.rules_version);
    let same = selfplay::game::Spec { rules_version: theirs.rules_version, ..ours };
    assert_eq!(format!("{:?}", same.to_json()), format!("{:?}", theirs.to_json()));
}
