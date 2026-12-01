//! State invariants, checked after every step by the fuzzer and the tests.

use crate::cardset::CardSet;
use crate::data::{bird, N_BONUS};
use crate::engine::{self, Node};
use crate::ids::*;
use crate::state::*;

pub fn validate(s: &GameState) -> Result<(), String> {
    let n = s.n() as usize;
    macro_rules! ensure {
        ($c:expr, $($m:tt)*) => { if !$c { return Err(format!($($m)*)); } };
    }

    // Every bird card is in exactly one place (RULES-CORE §1).
    let mut seen = CardSet::EMPTY;
    let place = |set: CardSet, what: &str, seen: &mut CardSet| -> Result<(), String> {
        if !seen.is_disjoint(&set) {
            return Err(format!("card in two places ({what}): {:?}", seen.intersect(&set)));
        }
        *seen = seen.union(&set);
        Ok(())
    };
    place(s.deck, "deck", &mut seen)?;
    place(s.discard, "discard", &mut seen)?;
    place(s.limbo, "limbo", &mut seen)?;
    place(s.tucked, "tucked", &mut seen)?;
    let mut tray = CardSet::EMPTY;
    for c in s.tray_cards() {
        ensure!(!tray.contains(c), "card twice in tray");
        tray.insert(c);
    }
    place(tray, "tray", &mut seen)?;
    for p in 0..n {
        let pl = &s.players[p];
        ensure!(pl.hand_public.minus(&pl.hand).is_empty(), "p{p} public card not in hand");
        place(pl.hand, "hand", &mut seen)?;
        let mut mat = CardSet::EMPTY;
        for h in HABITATS {
            let len = pl.birds_in(h);
            ensure!(len <= ROW_LEN, "row too long");
            for c in 0..ROW_LEN {
                let sl = pl.slot(h, c);
                if c < len {
                    ensure!(sl.bird != NO_BIRD, "p{p} gap in {h:?} at {c}");
                    let b = bird(CardId(sl.bird));
                    ensure!(sl.eggs <= b.egg_limit, "p{p} {} over egg limit", b.name);
                    ensure!(!mat.contains(CardId(sl.bird)), "bird twice on mat");
                    mat.insert(CardId(sl.bird));
                } else {
                    ensure!(*sl == MatSlot::EMPTY, "p{p} junk after row end in {h:?}");
                }
            }
        }
        place(mat, "mat", &mut seen)?;
        ensure!(pl.setup_food.iter().zip(pl.food.iter()).all(|(a, b)| a <= b), "p{p} setup food discards exceed food");
    }
    ensure!(seen == GameState::all_birds_in_game(&s.cfg), "cards lost or invented: {:?}",
        GameState::all_birds_in_game(&s.cfg).minus(&seen));
    // Tucked cards on mats match the tucked pile.
    let tucked_on_mats: u32 = (0..n)
        .map(|p| s.players[p].birds().map(|(_, _, sl)| sl.tucked as u32).sum::<u32>())
        .sum();
    ensure!(tucked_on_mats == s.tucked.len(), "tucked count {tucked_on_mats} != pile {}", s.tucked.len());

    ensure!(s.tucked_public.minus(&s.tucked).is_empty(), "public tucked card not tucked");

    // Bonus cards.
    let mut bonus = s.bonus_deck.0;
    for other in [s.bonus_discard.0, s.bonus_limbo.0].into_iter().chain((0..n).map(|p| s.players[p].bonus.0)) {
        ensure!(bonus & other == 0, "bonus card in two places");
        bonus |= other;
    }
    ensure!(bonus == (1u128 << N_BONUS) - 1, "bonus cards lost");

    // limbo holds only the Oystercatcher draft pool, while it is being drafted.
    let drafting = s.stack.iter().any(|f| matches!(f, crate::frame::Frame::Power(crate::power::PFrame::PoolDraw { .. } | crate::power::PFrame::PoolPick { .. })));
    ensure!(s.limbo.is_empty() || drafting, "limbo not empty outside the draft");

    // Birdfeeder: never empty while anyone could take from it (§6.2).
    ensure!(s.feeder_count() <= 5, "too many dice");

    // Cubes vs turns.
    if !s.over && s.round < 4 && s.stack.iter().all(|f| !matches!(f, crate::frame::Frame::SetupDone)) {
        let cubes: u32 = (0..n).map(|p| s.players[p].cubes as u32).sum();
        let per = [8u32, 7, 6, 5][s.round as usize];
        let taken = s.turns_this_round as u32;
        // The active player spends a cube when choosing an action, before the turn counts.
        ensure!(
            cubes + taken == per * n as u32 || cubes + taken + 1 == per * n as u32,
            "cubes {cubes} + turns {taken} vs {}", per * n as u32
        );
    }

    match engine::node(s) {
        Node::Decision(_) => {
            ensure!(s.feeder_count() > 0, "empty feeder at a decision");
            ensure!(!engine::legal_steps(s).is_empty(), "no legal steps");
        }
        Node::Chance => ensure!(!engine::chance_outcomes(s).is_empty(), "no outcomes"),
        Node::Terminal => ensure!(s.over, "terminal but not over"),
    }
    Ok(())
}
