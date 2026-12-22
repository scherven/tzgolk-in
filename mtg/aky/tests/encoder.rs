//! W2's acceptance: the encoder gives phase's bytes. The large run is
//! `aky-play check encoder --games 2000`.
#![recursion_limit = "1024"]

use mtg_ai::encoder::Encoder;
use mtg_ai::play::{D_ACT, D_HIDDEN, D_OBS};
use mtg_aky::encode::Decision;
use mtg_aky::support::{hex, test_file, Golden};

/// Every line of `tests/golden/encoder.jsonl` (made by `aky-play check golden`).
/// Needs MTG_FORMAT=set:FDN and the card data: the vocabulary is the format's.
#[test]
#[ignore = "W2: needs the encoder, the golden file and MTG_FORMAT"]
fn golden_decisions_encode_to_phases_bytes() {
    let text = std::fs::read_to_string(test_file("golden/encoder.jsonl")).expect("tests/golden/encoder.jsonl");
    let mut n = 0;
    for (k, line) in text.lines().enumerate() {
        let g: Golden = serde_json::from_str(line).unwrap_or_else(|e| panic!("line {}: {e}", k + 1));
        let step = g.view.declare.is_some().then(|| {
            let mut d = mtg_aky::steps::start(&g.view).expect("a creature to ask about");
            g.steps.iter().for_each(|&i| assert!(d.choose(i), "line {}: the declaration is over", k + 1));
            d
        });
        let d = Decision::new(std::sync::Arc::new(g.view), g.mode, step);
        let at = format!("line {}, {:?}", k + 1, d.view.ask.waiting);
        assert_eq!(d.ids, g.ids, "{at}: ids");
        let mut obs = vec![0; D_OBS];
        d.encode(&mut obs);
        assert_eq!(hex(&obs), g.obs, "{at}: observation");
        let mut sparse = Vec::new();
        d.encode_sparse(&mut sparse);
        sparse.sort();
        assert_eq!(sparse, g.sparse, "{at}: sparse ids");
        let mut hidden = vec![0; D_HIDDEN];
        d.encode_hidden(&mut hidden);
        assert_eq!(hex(&hidden), g.hidden, "{at}: hidden");
        let mut legal = Vec::new();
        d.legal(&mut legal);
        let mut rows = vec![0; legal.len() * D_ACT];
        d.action_features(&legal, &mut rows);
        assert_eq!(hex(&rows), g.rows, "{at}: rows");
        n += 1;
    }
    assert!(n >= 200, "only {n} decisions");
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
