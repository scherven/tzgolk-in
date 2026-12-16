//! State invariants, checked after every step by the fuzzer and the tests.

use crate::cardset::CardSet;
use crate::data::{bird, BONUS_CARDS, N_BONUS};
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
    place(s.aside, "aside", &mut seen)?;
    place(s.drawn, "drawn", &mut seen)?;
    place(s.gift, "gift", &mut seen)?;
    ensure!(s.held_public.minus(&s.aside.union(&s.drawn)).is_empty(), "held_public card not held");
    // Cards held aside exist only during the active player's turn (§EU-3.5);
    // drawn cards only while their keep/tuck choice is pending (§EU-7.8).
    let drawn_pick = s.stack.iter().any(|f| {
        matches!(
            f,
            crate::frame::Frame::Power(
                crate::power::PFrame::DrawnPick { .. }
                    | crate::power::PFrame::DrawnChoose { .. }
                    | crate::power::PFrame::HandOrTuck { .. }
                    | crate::power::PFrame::GiveCard { .. }
                    | crate::power::PFrame::OwlCheck { .. }
                    | crate::power::PFrame::OwlMore { .. }
                    | crate::power::PFrame::DrawnDeal { .. }
                    | crate::power::PFrame::DrawnTuckN { .. }
                    | crate::power::PFrame::DrawnTuckSome { .. }
                    | crate::power::PFrame::DrawnKeepN { .. }
                    | crate::power::PFrame::DrawnTuckOpt { .. }
                    | crate::power::PFrame::WarblerKeep { .. }
                    | crate::power::PFrame::WarblerFinal { .. }
                    | crate::power::PFrame::Promo(
                        crate::power::XFrame::LookKeep { .. }
                            | crate::power::XFrame::TopOrder { .. }
                            | crate::power::XFrame::PintailMore { .. }
                            | crate::power::XFrame::LuckAsk { .. }
                            | crate::power::XFrame::FernAsk { .. }
                            | crate::power::XFrame::DrawnDiscard { .. }
                    )
            )
        ) || matches!(f, crate::frame::Frame::PlayPick { src: crate::frame::PlaySrc::Drawn(..), .. })
            || matches!(f, crate::frame::Frame::DrawDeck { dest: crate::frame::DrawDest::Reveal { kind: crate::frame::RevealKind::Luck, .. } })
    });
    ensure!(s.drawn.is_empty() || drawn_pick, "drawn cards with no pending choice");
    ensure!(s.aside.is_empty() || !s.round_end, "cards held aside at round end");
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
            ensure!(pl.spaces_in(h) <= ROW_LEN, "p{p} row {h:?} covers {} spaces", pl.spaces_in(h));
            for c in 0..ROW_LEN {
                let sl = pl.slot(h, c);
                if c < len {
                    ensure!(sl.bird != NO_BIRD, "p{p} gap in {h:?} at {c}");
                    let b = bird(CardId(sl.bird));
                    // Asian Koel may go 3 over the limit, on a bird with a
                    // nest (RULES-ASIA §AS-3.5).
                    let over = if s.cfg.asia() && b.nest != crate::data::Nest::NoNest { 3 } else { 0 };
                    ensure!(sl.eggs <= b.egg_limit + over, "p{p} {} over egg limit", b.name);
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
    // Tucked cards on mats match the tucked pile (cards paid for a bird's
    // [rodent] are tucked once the bird is placed, §EU-7.2).
    let pending: u32 = s
        .stack
        .iter()
        .map(|f| match *f {
            crate::frame::Frame::PlayCards { used, .. } => used as u32,
            crate::frame::Frame::PlaceBird { tuck, .. } => tuck as u32,
            _ => 0,
        })
        .sum::<u32>();
    let tucked_on_mats: u32 = (0..n)
        .map(|p| s.players[p].birds().map(|(_, _, sl)| sl.tucked as u32).sum::<u32>())
        .sum::<u32>()
        + pending
        + s.tucked_lost as u32;
    // Hummingbirds tucked by Bat Falcon are tucked cards too (§AM-6.1).
    let tucked_cards = s.tucked.len() + s.hum_tucked.count_ones();
    ensure!(tucked_on_mats == tucked_cards, "tucked count {tucked_on_mats} != pile {tucked_cards}");

    ensure!(s.tucked_public.minus(&s.tucked).is_empty(), "public tucked card not tucked");

    // Bonus cards.
    let mut bonus = s.bonus_deck.0;
    for other in [s.bonus_discard.0, s.bonus_limbo.0, s.shared_bonus.0].into_iter().chain((0..n).map(|p| s.players[p].bonus.0)) {
        ensure!(bonus & other == 0, "bonus card in two places");
        bonus |= other;
    }
    let in_game = (0..N_BONUS).filter(|&i| s.cfg.has_set(BONUS_CARDS[i].set)).fold(0u128, |m, i| m | 1 << i);
    ensure!(bonus == in_game, "bonus cards lost or invented");
    let in_hands = (0..n).fold(0u128, |m, p| m | s.players[p].bonus.0);
    ensure!(s.bonus_public.0 & !in_hands == 0, "public bonus card not in a hand");
    // ---- promo packs (RULES-PROMOS) ----
    let mut tops = 0usize;
    let mut gap = false;
    for &c in s.deck_top.iter() {
        if c == NO_BIRD {
            gap = true;
            continue;
        }
        ensure!(!gap, "gap in the known deck top");
        ensure!(s.deck.contains(CardId(c)), "known deck-top card {c} not in the deck");
        ensure!(s.deck_top.iter().filter(|&&d| d == c).count() == 1, "deck-top card twice");
        tops += 1;
    }
    ensure!(tops <= s.deck.len() as usize, "more known top cards than the deck");
    let tiles: usize = (0..n).map(|p| s.players[p].birds().filter(|(_, _, sl)| sl.goal_tile).count()).sum();
    ensure!(tiles <= s.goal_taken.count_ones() as usize, "more cached goal tiles than goals taken");
    if !s.round_end && !s.game_end {
        ensure!(s.drawn.is_empty() || s.stack.len() > 0, "cards left drawn");
    }

    // Nectar (RULES-OCEANIA §OC-2): only with Oceania or Americas; the
    // spent-nectar spaces only with Oceania (AE p.7).
    for p in 0..n {
        let pl = &s.players[p];
        if !s.cfg.nectar() {
            ensure!(pl.food[Food::Nectar as usize] == 0, "p{p} nectar without Oceania or Americas");
            ensure!(pl.birds().all(|(_, _, sl)| sl.cached[Food::Nectar as usize] == 0), "p{p} cached nectar without Oceania or Americas");
        }
        if !s.cfg.oceania() {
            ensure!(pl.spent_nectar == [0; 3], "p{p} spent nectar without Oceania");
        }
    }

    // Hummingbirds (RULES-AMERICAS §AM-2): each in exactly one place.
    {
        let mut all = 0u64;
        let mut add = |m: u64, what: &str| -> Result<(), String> {
            if all & m != 0 {
                return Err(format!("hummingbird in two places ({what}): {:#x}", all & m));
            }
            all |= m;
            Ok(())
        };
        add(s.hum_deck, "deck")?;
        add(s.hum_discard, "discard")?;
        add(s.hum_limbo, "limbo")?;
        add(s.hum_tucked, "tucked")?;
        for k in 0..5 {
            add(s.garden[k], "garden")?;
            // Heights are distinct within a stack; birds out of the garden have none.
            let mut hs = 0u64;
            for i in 0..crate::data::N_HUM {
                if s.garden[k] >> i & 1 == 1 {
                    let h = s.hum_h[i];
                    ensure!(h > 0 && h < 64 && hs >> h & 1 == 0, "garden {k}: bad height {h}");
                    hs |= 1 << h;
                }
            }
        }
        for p in 0..n {
            for h in 0..3 {
                let x = s.players[p].hum[h];
                if x != NO_HUM {
                    add(1 << x, "mat")?;
                }
            }
            ensure!(s.players[p].track.iter().all(|&t| t <= crate::data::TRACK_TOP), "p{p} track off the end");
            ensure!(
                s.players[p].track.iter().zip(s.players[p].track_max.iter()).all(|(&t, &m)| t <= m && m <= crate::data::TRACK_TOP),
                "p{p} track above its maximum"
            );
            ensure!((s.players[p].track_side as usize) < crate::data::TRACK_SIDES.len(), "p{p} track side");
            if let Some((col, k)) = (0..3).find_map(|h| s.players[p].hornero_at(Habitat::from_index(h))) {
                ensure!(col < ROW_LEN && k > 0, "p{p} Hornero eggs {col}/{k}");
            }
        }
        for i in 0..crate::data::N_HUM {
            if all >> i & 1 == 0 || (0..5).all(|k| s.garden[k] >> i & 1 == 0) {
                ensure!(s.hum_h[i] == 0, "hummingbird {i} has a height outside the garden");
            }
        }
        let expect = if s.cfg.americas() { crate::hum::all_hums() } else { 0 };
        ensure!(all == expect, "hummingbirds lost or invented: {:#x} vs {:#x}", all, expect);
        let looking = s.stack.iter().any(|f| {
            matches!(
                f,
                crate::frame::Frame::Power(crate::power::PFrame::BatCheck { .. })
                    | crate::frame::Frame::DrawHum { dest: crate::frame::HumDest::Look { .. } }
            )
        });
        ensure!(s.hum_limbo == 0 || looking, "hummingbirds looked at with no Bat Falcon pending");
        let gifting = s.stack.iter().any(|f| {
            matches!(
                f,
                crate::frame::Frame::Power(
                    crate::power::PFrame::WarblerKeep { .. }
                        | crate::power::PFrame::WarblerCollect { .. }
                        | crate::power::PFrame::WarblerFinal { .. }
                )
            )
        });
        ensure!(s.gift.is_empty() || gifting, "gift cards with no Yellow Warbler pending");
        if !s.cfg.reset_pinks() {
            ensure!(s.pending_reset == 0 && s.reset_foods == [0; MAX_PLAYERS], "reset windows without Americas");
        }
    }
    // Dice show only the faces of the dice in play.
    let faces = s.cfg.die_faces();
    ensure!(FACES.iter().all(|f| s.feeder[*f as usize] == 0 || faces.contains(f)), "feeder face not on these dice");

    // limbo holds only the Oystercatcher draft pool, while it is being drafted.
    let drafting = s.stack.iter().any(|f| matches!(f, crate::frame::Frame::Power(crate::power::PFrame::PoolDraw { .. } | crate::power::PFrame::PoolPick { .. })));
    ensure!(s.limbo.is_empty() || drafting, "limbo not empty outside the draft");

    // Birdfeeder: never empty while anyone could take from it (§6.2).
    ensure!(s.feeder_count() <= 5, "too many dice");

    // Cubes vs turns.
    if !s.over && s.round < 4 && s.stack.iter().all(|f| !matches!(f, crate::frame::Frame::SetupDone)) {
        let cubes: u32 = (0..n).map(|p| s.players[p].cubes as u32).sum();
        let per = engine::turns_in_round(s, s.round as usize) as u32;
        let taken = s.turns_this_round as u32;
        // The active player spends a cube when choosing an action, before the turn counts.
        ensure!(
            cubes + taken == per * n as u32 || cubes + taken + 1 == per * n as u32,
            "cubes {cubes} + turns {taken} vs {}", per * n as u32
        );
        // Every cube is either in hand or on an action row (§EU-2.2).
        for p in 0..n {
            let pl = &s.players[p];
            let placed: u32 = pl.cubes_on.iter().map(|&k| k as u32).sum();
            ensure!(pl.cubes as u32 + placed == per, "p{p} cubes {} + placed {placed} vs {per}", pl.cubes);
        }
    }

    // Turn bookkeeping (RULES-EUROPEAN §EU-3.3–3.5, RULES-OCEANIA §OC-7.1).
    use crate::frame::Frame;
    use crate::power::PFrame;
    let active = s.active.idx();
    ensure!(s.players[active].eot_pink == 0 || s.round_end || s.over, "eot_pink set on the active player");
    // A turn boundary: the next turn's first decision, nothing pending.
    let boundary = s.stack.len() == 2
        && matches!(s.stack.top(), Some(Frame::ChooseAction))
        && matches!(s.stack.iter().next(), Some(Frame::EndTurn));
    let outside_turn = s.round_end || s.over || boundary;
    if outside_turn {
        ensure!(s.pending_tuck == 0 && s.pending_nectar == 0 && s.pending_reset == 0, "pending tuck/nectar/reset windows outside a turn");
        ensure!(!boundary || (0..n).all(|p| s.players[p].hum_returned == 0), "returned hummingbirds at a turn boundary");
        ensure!((0..n).all(|p| s.players[p].eot_pink == 0), "end-of-turn pinks left outside a turn");
        ensure!(s.turn_gained == 0, "turn_gained {:#b} outside a turn", s.turn_gained);
        ensure!(s.aside.is_empty() && s.aside_keeps == 0, "held-aside cards or keeps outside a turn");
        ensure!(s.eot_discards == 0, "end-of-turn discards outside a turn");
        ensure!(s.laid_turn == 0 && s.fed_turn == 0 && s.verditer == 0, "Asia turn bookkeeping outside a turn");
    }
    // Copied bonus cards (RULES-ASIA §AS-3.8): only at the game end, valid ids.
    for p in 0..n {
        for &b in s.players[p].copied.iter() {
            ensure!(b == NO_COPY || (s.game_end || s.over) && (b as usize) < N_BONUS, "p{p} copied bonus {b}");
        }
    }
    if boundary {
        ensure!(s.drawn.is_empty() && s.held_public.is_empty(), "drawn cards at a turn boundary");
    }
    // Cards held aside carry at least one keep while the turn goes on.
    ensure!(s.aside.is_empty() || s.aside_keeps > 0, "held-aside cards with no keep");
    // `drawn` belongs to the player whose keep/tuck choice is pending.
    for f in s.stack.iter() {
        if let Frame::Power(
            PFrame::DrawnPick { p, .. }
            | PFrame::DrawnChoose { p, .. }
            | PFrame::HandOrTuck { p, .. }
            | PFrame::GiveCard { p }
            | PFrame::OwlCheck { p, .. }
            | PFrame::OwlMore { p, .. }
            | PFrame::DrawnDeal { p, .. }
            | PFrame::DrawnTuckN { p, .. }
            | PFrame::DrawnTuckSome { p, .. }
            | PFrame::DrawnKeepN { p, .. }
            | PFrame::DrawnTuckOpt { p, .. }
            | PFrame::WarblerKeep { q: p, .. }
            | PFrame::WarblerFinal { p, .. },
        ) = *f
        {
            ensure!(s.drawn_owner == p, "drawn_owner {:?} but {:?} is pending", s.drawn_owner, f);
        }
        if let Frame::DrawDeck { dest: crate::frame::DrawDest::Drawn(p) | crate::frame::DrawDest::Owl { p, .. } } = *f {
            ensure!(s.drawn_owner == p, "drawn_owner {:?} but {:?} is pending", s.drawn_owner, f);
        }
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
