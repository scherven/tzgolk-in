//! The observation encoder sees only what its seat can see (TRAINING.md §3).
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use wingspan::determinize::{determinize, hidden_birds};
use wingspan::encode::{encode, rel_action_id, CARD_CAP, D_DENSE, N_CARD_ROWS};
use wingspan::engine::{self, Node};
use wingspan::frame::N_STEP_IDS;
use wingspan::ids::*;
use wingspan::Config;

/// A state and any determinization of it for seat `o` differ only in what `o`
/// cannot see, so they must encode identically for `o`. The test also checks
/// that the determinizations really did move hidden cards, so it is not
/// passing vacuously.
#[test]
fn hidden_information_does_not_change_the_encoding() {
    let mut moved = 0;
    let mut checked = 0;
    for seed in 0..30u64 {
        let n = 2 + (seed % 4) as u8;
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(Config::core(n));
        let mut k = 0;
        loop {
            if k % 7 == 0 {
                for o in 0..n {
                    let o = Seat(o);
                    let base = encode(&s, o);
                    for _ in 0..3 {
                        let t = determinize(&s, o, &mut rng);
                        if (0..n as usize).any(|q| t.players[q].hand != s.players[q].hand) || t.deck != s.deck {
                            moved += 1;
                        }
                        let e = encode(&t, o);
                        assert_eq!(&base.dense[..], &e.dense[..], "seed {seed} step {k}: dense differs");
                        let (mut a, mut b) = (base.cards.clone(), e.cards.clone());
                        a.sort();
                        b.sort();
                        assert_eq!(a, b, "seed {seed} step {k}: cards differ");
                        checked += 1;
                    }
                }
            }
            k += 1;
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let oc = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, oc);
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    assert!(checked > 1000, "{checked}");
    assert!(moved > checked / 2, "determinizations rarely moved anything: {moved}/{checked}");
}

/// Changing a card the observer cannot see (swap an opponent's private hand
/// card with a deck card by hand) leaves the encoding unchanged; changing one
/// of the observer's own cards changes it.
#[test]
fn swapping_an_opponents_private_card_is_invisible() {
    let mut rng = SmallRng::seed_from_u64(7);
    let mut s = engine::new_game(Config::core(4));
    // Play into round 1 so hands have private cards.
    for _ in 0..200 {
        match engine::node(&s) {
            Node::Terminal => break,
            Node::Chance => {
                let oc = engine::sample_chance(&s, &mut rng);
                engine::apply_chance(&mut s, oc);
            }
            Node::Decision(_) => {
                let ls = engine::legal_steps(&s);
                engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
            }
        }
    }
    let me = Seat(0);
    let opp = Seat(1);
    let hidden = hidden_birds(&s, me);
    let private = s.players[1].hand.minus(&s.players[1].hand_public);
    let a = private.iter().next().expect("opponent has a private card");
    let b = s.deck.iter().next().expect("deck not empty");
    assert!(hidden.contains(a) && hidden.contains(b));
    let mut t = s;
    t.player_mut(opp).hand.remove(a);
    t.player_mut(opp).hand.insert(b);
    t.deck.remove(b);
    t.deck.insert(a);
    let (ea, eb) = (encode(&s, me), encode(&t, me));
    assert_eq!(&ea.dense[..], &eb.dense[..]);
    assert_eq!(ea.cards, eb.cards);
    // The opponent sees its own hand change.
    assert_ne!(encode(&s, opp).cards, encode(&t, opp).cards);
}

#[test]
fn encoding_is_in_range() {
    let mut rng = SmallRng::seed_from_u64(3);
    for seed in 0..10u64 {
        let mut s = engine::new_game(Config::core(2 + (seed % 4) as u8));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let oc = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, oc);
                }
                Node::Decision(m) => {
                    let e = encode(&s, m);
                    assert_eq!(e.dense.len(), D_DENSE);
                    assert!(e.cards.len() <= CARD_CAP && !e.truncated);
                    assert!(e.cards.iter().all(|&c| (c as usize) < N_CARD_ROWS));
                    let ls = engine::legal_steps(&s);
                    for &st in &ls {
                        assert!((rel_action_id(st, m, s.n()) as usize) < N_STEP_IDS);
                    }
                    // Distinct steps keep distinct policy ids.
                    let mut ids: Vec<u16> = ls.iter().map(|&st| rel_action_id(st, m, s.n())).collect();
                    ids.sort();
                    ids.dedup();
                    assert_eq!(ids.len(), ls.len());
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
}

/// The frame's variant name (`Power` frames: the power frame's name).
fn variant_name(f: &wingspan::frame::Frame) -> String {
    let d = format!("{f:?}");
    let mut parts = d.split(|c: char| c == ' ' || c == '{' || c == '(').filter(|x| !x.is_empty());
    let first = parts.next().unwrap().to_string();
    if first == "Power" {
        let second = parts.next().unwrap();
        if second == "Promo" {
            format!("Power::Promo::{}", parts.next().unwrap())
        } else {
            format!("Power::{second}")
        }
    } else {
        first
    }
}

/// Every combination of the implemented big expansions (core always in),
/// plus each promo pack alone, the promo packs together, and every set: all
/// 2^10 combinations would take too long (RULES-PROMOS §PR-1.1).
fn set_combinations() -> Vec<u16> {
    use wingspan::agent::implemented_sets;
    use wingspan::data::Set;
    let all = implemented_sets();
    let core = 1u16 << Set::Core as u16;
    let promos = wingspan::Config::PROMO_BITS;
    let extra: Vec<u16> = (0..16).map(|b| 1u16 << b).filter(|&b| all & b != 0 && b != core && b & promos == 0).collect();
    let mut v: Vec<u16> = (0..1u32 << extra.len())
        .map(|k| extra.iter().enumerate().filter(|(i, _)| k >> i & 1 == 1).fold(core, |m, (_, &b)| m | b))
        .collect();
    for b in (0..16).map(|b| 1u16 << b).filter(|&b| all & b & promos != 0) {
        v.push(core | b);
    }
    if all & promos != 0 {
        v.push(core | (all & promos));
        v.push(all);
    }
    v
}

/// Random games with every combination of the implemented sets (so Asia,
/// Americas and the promos join automatically once their powers exist):
/// - every decision met is encoded (the frame maps exhaustively: a new
///   variant does not compile) with in-range rows, distinct policy ids, and
///   a kind id that no other frame variant shares;
/// - a state and its determinizations encode identically for every seat
///   (hidden information never leaks into the observation), and the
///   determinizations do move hidden cards, held-aside and drawn ones included.
#[test]
fn every_set_encodes_every_decision_without_leaking() {
    use std::collections::BTreeMap;
    use wingspan::encode::{frame_kind, N_FRAME_KINDS};
    let combos = set_combinations();
    assert!(combos.len() >= 4, "core, european, oceania and both expected: {combos:?}");
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_kind: BTreeMap<usize, String> = BTreeMap::new();
    let (mut checked, mut moved, mut decisions, mut truncated) = (0u64, 0u64, 0u64, 0u64);
    for (ci, &sets) in combos.iter().enumerate() {
        for g in 0..40u64 {
            let seed = 1000 * ci as u64 + g;
            let n = 2 + (g % 4) as u8;
            let mut rng = SmallRng::seed_from_u64(seed);
            let mut s = engine::new_game(wingspan::agent::game_config(n, sets));
            let mut k = 0u64;
            loop {
                if let Some(f) = s.stack.top() {
                    let name = variant_name(f);
                    let kd = frame_kind(f);
                    assert!(kd < N_FRAME_KINDS, "{name}: kind {kd}");
                    if let Some(prev) = by_kind.insert(kd, name.clone()) {
                        assert_eq!(prev, name, "two frame variants share kind {kd}");
                    }
                    kinds.insert(name, kd);
                }
                if k % 5 == 0 {
                    for o in 0..n {
                        let o = Seat(o);
                        let base = encode(&s, o);
                        for _ in 0..2 {
                            let t = determinize(&s, o, &mut rng);
                            if (0..n as usize).any(|q| t.players[q].hand != s.players[q].hand)
                                || t.deck != s.deck
                                || t.aside != s.aside
                                || t.drawn != s.drawn
                            {
                                moved += 1;
                            }
                            let e = encode(&t, o);
                            assert_eq!(&base.dense[..], &e.dense[..], "sets {sets:#x} seed {seed} node {k}: dense differs for {o:?} at {:?}", s.stack.top());
                            let (mut a, mut b) = (base.cards.clone(), e.cards.clone());
                            a.sort();
                            b.sort();
                            assert_eq!(a, b, "sets {sets:#x} seed {seed} node {k}: cards differ for {o:?} at {:?}", s.stack.top());
                            checked += 1;
                        }
                    }
                }
                k += 1;
                match engine::node(&s) {
                    Node::Terminal => break,
                    Node::Chance => {
                        let oc = engine::sample_chance(&s, &mut rng);
                        engine::apply_chance(&mut s, oc);
                    }
                    Node::Decision(m) => {
                        decisions += 1;
                        let e = encode(&s, m);
                        truncated += e.truncated as u64;
                        assert!(e.cards.len() <= CARD_CAP);
                        assert!(e.cards.iter().all(|&c| (c as usize) < N_CARD_ROWS));
                        let ls = engine::legal_steps(&s);
                        let mut ids: Vec<u16> = ls.iter().map(|&st| rel_action_id(st, m, s.n())).collect();
                        assert!(ids.iter().all(|&i| (i as usize) < N_STEP_IDS));
                        ids.sort();
                        ids.dedup();
                        assert_eq!(ids.len(), ls.len(), "distinct steps share a policy id at {:?}", s.stack.top());
                        engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                    }
                }
            }
        }
    }
    eprintln!(
        "{} set combinations: {decisions} decisions, {checked} determinizations checked ({moved} moved cards), {truncated} truncated, {} frame kinds met",
        combos.len(),
        kinds.len()
    );
    assert!(checked > 5000, "{checked}");
    assert!(moved > checked / 2, "determinizations rarely moved anything: {moved}/{checked}");
    // Random play reaches most frame kinds; a sharp drop means the test stopped
    // exercising the expansions.
    assert!(kinds.len() >= 70, "only {} frame kinds met: {:?}", kinds.len(), kinds.keys());
}

/// A card given to a Yellow Warbler's owner (Americas, `GameState::gift`)
/// is known to the owner and to its giver only: swapping it with a deck card
/// leaves every other player's encoding unchanged (RULES-AMERICAS §AM-6.3).
#[test]
fn warbler_gifts_are_private() {
    use wingspan::data::Set;
    let mut seen_zone = 0;
    for seed in 0..400u64 {
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut s = engine::new_game(wingspan::agent::game_config(4, 1 | 1 << Set::Americas as u16));
        loop {
            let private = s.gift;
            if let (Some(a), Some(b)) = (private.iter().next(), s.deck.iter().next()) {
                let owner = s.gift_owner;
                let giver = s.seats().find(|&q| s.players[q.idx()].seen.contains(a));
                for o in s.seats().filter(|&o| o != owner && Some(o) != giver) {
                    let mut t = s;
                    t.gift.remove(a);
                    t.gift.insert(b);
                    t.deck.remove(b);
                    t.deck.insert(a);
                    for q in 0..MAX_PLAYERS {
                        if t.players[q].seen.contains(a) {
                            t.players[q].seen.remove(a);
                            t.players[q].seen.insert(b);
                        }
                    }
                    let (ea, eb) = (encode(&s, o), encode(&t, o));
                    assert_eq!(&ea.dense[..], &eb.dense[..]);
                    let (mut x, mut y) = (ea.cards.clone(), eb.cards.clone());
                    x.sort();
                    y.sort();
                    assert_eq!(x, y);
                }
                let (mut x, mut y) = (encode(&s, owner).cards, {
                    let mut t = s;
                    t.gift.remove(a);
                    t.gift.insert(b);
                    t.deck.remove(b);
                    t.deck.insert(a);
                    encode(&t, owner).cards
                });
                x.sort();
                y.sort();
                assert_ne!(x, y, "the owner sees the difference");
                seen_zone += 1;
            }
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let oc = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, oc);
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
        if seen_zone > 5 {
            break;
        }
    }
    assert!(seen_zone > 0, "no game gave a Yellow Warbler card");
}

/// A card held aside by the active player (European) is invisible to the
/// others: swapping it with a deck card leaves their encoding unchanged.
#[test]
fn held_aside_and_drawn_cards_are_private() {
    let mut seen_zone = 0;
    for seed in 0..200u64 {
        let mut rng = SmallRng::seed_from_u64(seed);
        let sets = wingspan::agent::implemented_sets();
        let mut s = engine::new_game(wingspan::agent::game_config(3, sets));
        loop {
            let private = s.aside.union(&s.drawn).minus(&s.held_public);
            if let (Some(a), Some(b)) = (private.iter().next(), s.deck.iter().next()) {
                let holder = if s.aside.contains(a) { s.active } else { s.drawn_owner };
                for o in s.seats().filter(|&o| o != holder) {
                    let mut t = s;
                    if t.aside.contains(a) {
                        t.aside.remove(a);
                        t.aside.insert(b);
                    } else {
                        t.drawn.remove(a);
                        t.drawn.insert(b);
                    }
                    t.deck.remove(b);
                    t.deck.insert(a);
                    let (ea, eb) = (encode(&s, o), encode(&t, o));
                    assert_eq!(&ea.dense[..], &eb.dense[..]);
                    let (mut x, mut y) = (ea.cards.clone(), eb.cards.clone());
                    x.sort();
                    y.sort();
                    assert_eq!(x, y);
                    // The holder sees the difference.
                    let (mut x, mut y) = (encode(&s, holder).cards, encode(&t, holder).cards);
                    x.sort();
                    y.sort();
                    assert_ne!(x, y);
                }
                seen_zone += 1;
            }
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let oc = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, oc);
                }
                Node::Decision(_) => {
                    let ls = engine::legal_steps(&s);
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
        if seen_zone > 20 {
            break;
        }
    }
    assert!(seen_zone > 0, "no game held a private card aside or drawn");
}
