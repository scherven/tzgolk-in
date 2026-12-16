//! Per-bird power tests for the promo packs (RULES-PROMOS §PR-6), part 0:
//! shared examples. Every promo bird is named in some test of
//! `tests/powers_promos*.rs`; each family test runs its power through a real
//! turn (or the round end / game end, or another player's turn for pinks).
//! tools/status.py counts the names for the "power test" bar.

mod common;
mod promo_helpers;
use promo_helpers::*;

/// §PR-2.3: a revealed draw: [invertebrate] in the cost gains 1 (Ruddy Turnstone).
#[test]
fn reveal_gain_inv_ruddy_turnstone() {
    let (mut s, p, h) = at_offer("Ruddy Turnstone", 1);
    activate(&mut s, h);
    let before = food(&s, p)[Food::Invertebrate as usize];
    draw_this(&mut s, "Killdeer"); // [inv] in its cost
    assert_eq!(food(&s, p)[Food::Invertebrate as usize], before + 1);
    assert!(s.discard.contains(card("Killdeer")));
    assert_eq!(wingspan::power::discard_top(&s), Some(card("Killdeer")));
}
