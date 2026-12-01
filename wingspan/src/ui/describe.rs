//! Human-readable text for frames, steps, chance outcomes, goals and powers.
//!
//! Everything here has a generic fallback (the `Debug` text), so new frames,
//! steps or powers from later engine work still render — just less nicely
//! until a line is added here. The wildcard arms are deliberate.

use crate::data::{self, bird, Goal, BONUS_CARDS};
use crate::frame::{DrawDest, Frame, Outcome, PlaySrc, Step};
use crate::ids::*;
use crate::power::{self, PFrame};
use crate::state::{GameState, NO_BIRD};

pub const FOOD_NAMES: [&str; N_FOOD] = ["invertebrate", "seed", "fish", "fruit", "rodent", "nectar"];
pub const FACE_NAMES: [&str; N_FACES] =
    ["invertebrate", "seed", "fish", "fruit", "rodent", "invertebrate/seed", "nectar/fruit", "nectar/seed"];
pub const HABITAT_NAMES: [&str; 3] = ["forest", "grassland", "wetland"];
pub const ACTION_NAMES: [&str; 4] = ["play a bird", "gain food", "lay eggs", "draw cards"];

pub fn seat_name(p: Seat) -> String {
    format!("P{}", p.0 + 1)
}

pub fn food(f: Food) -> &'static str {
    FOOD_NAMES.get(f as usize).copied().unwrap_or("?")
}

pub fn habitat(h: Habitat) -> &'static str {
    HABITAT_NAMES.get(h as usize).copied().unwrap_or("?")
}

pub fn card_name(c: CardId) -> String {
    data::BIRDS.get(c.0 as usize).map_or_else(|| format!("card #{}", c.0), |b| b.name.to_string())
}

fn card16(c: u16) -> String {
    card_name(CardId(c))
}

pub fn bonus_name(b: BonusId) -> String {
    BONUS_CARDS.get(b.0 as usize).map_or_else(|| format!("bonus #{}", b.0), |d| d.name.to_string())
}

/// "Forest 2 (Acorn Woodpecker)" for seat `p`'s mat slot.
pub fn slot_text(s: &GameState, p: Seat, h: Habitat, c: usize) -> String {
    let sl = s.player(p).slot(h, c);
    let name = if sl.bird == NO_BIRD { "empty".to_string() } else { card16(sl.bird) };
    let mut hn = habitat(h).to_string();
    hn[..1].make_ascii_uppercase();
    format!("{hn} {} ({name})", c + 1)
}

fn slot_idx_text(s: &GameState, p: Seat, i: u8) -> String {
    if i as usize >= 15 {
        return "-".into();
    }
    let (h, c) = power::slot_of(i);
    slot_text(s, p, h, c)
}

/// Food bitmask (bit = `Food as u8`) as "invertebrate/seed".
pub fn food_mask(mask: u8) -> String {
    let v: Vec<&str> = (0..N_FOOD).filter(|&i| mask >> i & 1 == 1).map(|i| FOOD_NAMES[i]).collect();
    if v.len() == 5 {
        "any food".into()
    } else {
        v.join("/")
    }
}

/// The power of a card as text: the engine's encoding (`Debug`), with food
/// masks spelled out.
pub fn power_text(c: CardId) -> String {
    let d = format!("{:?}", power::power_of(c));
    // Replace "mask: N" by the food names.
    let mut out = String::new();
    let mut rest = d.as_str();
    while let Some(i) = rest.find("mask: ") {
        out.push_str(&rest[..i + 6]);
        rest = &rest[i + 6..];
        let n = rest.find(|ch: char| !ch.is_ascii_digit()).unwrap_or(rest.len());
        match rest[..n].parse::<u8>() {
            Ok(m) => out.push_str(&food_mask(m)),
            Err(_) => out.push_str(&rest[..n]),
        }
        rest = &rest[n..];
    }
    out.push_str(rest);
    out
}

pub fn goal_text(g: Goal) -> String {
    #[allow(unreachable_patterns)]
    match g {
        Goal::BirdsIn(h) => format!("birds in {}", habitat(h)),
        Goal::EggsIn(h) => format!("eggs in {}", habitat(h)),
        Goal::EggsInNest(n) => format!("eggs in {n:?} nests"),
        Goal::NestBirdsWithEgg(n) => format!("{n:?}-nest birds with an egg"),
        Goal::EggSets => "egg sets (eggs in each habitat)".into(),
        Goal::TotalBirds => "total birds".into(),
        g => format!("{g:?}"),
    }
}

fn action_name(a: u8) -> String {
    ACTION_NAMES.get(a as usize).map_or_else(|| format!("action {a}"), |s| s.to_string())
}

/// What the decision on top of the stack is asking, in words.
pub fn prompt(s: &GameState) -> String {
    let Some(f) = s.stack.top() else { return "Game over".into() };
    #[allow(unreachable_patterns)]
    match *f {
        Frame::SetupDiscardBird { .. } => "Setup: discard dealt birds you don't want, in list order (Stop keeps the rest)".into(),
        Frame::SetupDiscardFood { left, .. } => format!("Setup: discard {left} more food (one per bird kept)"),
        Frame::SetupKeepBonus { .. } => "Setup: keep one bonus card".into(),
        Frame::ChooseAction => "Choose an action, or a bird to play".into(),
        Frame::PlayPick { src: PlaySrc::Action, .. } => "Choose a bird to play".into(),
        Frame::PlayPick { src: PlaySrc::Extra(h), .. } => format!("You may play another bird in {}", habitat(h)),
        Frame::PlayPick { src: PlaySrc::Paid(h, _), .. } => format!("Play another bird in {}", habitat(h)),
        Frame::PlayHabitat { card, .. } => format!("Choose a habitat for {}", card16(card)),
        Frame::PlayEggs { card, left, .. } => format!("Egg cost of {}: remove {left} more egg(s)", card16(card)),
        Frame::PlayFood { card, .. } => format!("Pay food for {}", card16(card)),
        Frame::TakeDice { left, .. } => format!("Take {left} more die/dice from the birdfeeder"),
        Frame::FoodBonus { .. } => "Discard a bird card for one more die?".into(),
        Frame::LayEggs { left, .. } => format!("Lay {left} more egg(s)"),
        Frame::EggBonus { .. } => "Pay a food for one more egg?".into(),
        Frame::DrawCards { left, .. } => format!("Draw {left} more card(s): tray or deck"),
        Frame::CardBonus { .. } => "Discard an egg for one more card?".into(),
        Frame::OfferBrown { p, h, col } => {
            let sl = s.player(p).slot(h, col as usize);
            let pw = if sl.bird == NO_BIRD { String::new() } else { power_text(CardId(sl.bird)) };
            format!("Use the brown power of {}?  [{pw}]", slot_text(s, p, h, col as usize))
        }
        Frame::EndTurnDiscard { .. } => format!("End of turn: discard {} card(s)", s.eot_discards),
        Frame::Power(pf) => power_prompt(s, &pf),
        f => format!("{f:?}"),
    }
}

fn power_prompt(s: &GameState, pf: &PFrame) -> String {
    #[allow(unreachable_patterns)]
    match *pf {
        PFrame::FeederGain { mask, .. } => format!("Power: take a die ({}) from the birdfeeder", food_mask(mask)),
        PFrame::CacheChoice { p, slot, food: f } => {
            format!("Cache the {} on {}? (No keeps it in your supply)", food(f), slot_idx_text(s, p, slot))
        }
        PFrame::GainChoice { left, mask, .. } => format!("Power: gain {left} food ({}) from the supply", food_mask(mask)),
        PFrame::PickEgg { .. } => "Power: discard an egg from one of your birds".into(),
        PFrame::LayNest { nests, second, .. } => {
            // `nests` is a bitmask of acceptable nest types (European: "bowl or ground").
            let n = if nests == u8::MAX || nests == 0 { "any".to_string() } else { format!("nest mask {nests:#b}") };
            format!("Power: lay an egg on {n} bird{}", if second { " (then may lay another)" } else { "" })
        }
        PFrame::TuckHand { p, slot, .. } => format!("Power: tuck a card from hand behind {}", slot_idx_text(s, p, slot)),
        PFrame::MoveBird { p, h, c } => format!("Power: move {} to another habitat", slot_text(s, p, h, c as usize)),
        PFrame::RepeatPick { h, .. } => format!("Power: choose a brown power in {} to repeat", habitat(h)),
        PFrame::TradeGive { .. } => "Power: trade — give one food".into(),
        PFrame::TradeGet { gave, .. } => format!("Power: trade — take a food for your {}", food(gave)),
        PFrame::ChooseFirst { .. } => "Power: choose who gains first".into(),
        PFrame::GainAll { food: f, .. } => format!("Power: gain every {} die (reset the feeder first?)", food(f)),
        PFrame::PoolDraw { left, .. } => format!("Power: draw {left} more card(s) for the pool"),
        PFrame::PoolPick { .. } => "Power: pick a card from the pool".into(),
        PFrame::BonusKeep { .. } => "Power: keep one bonus card".into(),
        PFrame::OfferWhite { p, h, c } => format!("Use the when-played power of {}?", slot_text(s, p, h, c as usize)),
        PFrame::OfferPink { q, slot, .. } => {
            let (h, c) = power::slot_of(slot);
            let sl = s.player(q).slot(h, c);
            let pw = if sl.bird == NO_BIRD { String::new() } else { power_text(CardId(sl.bird)) };
            format!("Use the pink power of {}?  [{pw}]", slot_text(s, q, h, c))
        }
        PFrame::LaySome { p, slot, left, .. } => {
            format!("Power: lay up to {left} more egg(s) on {} (an egg can cost you points)", slot_idx_text(s, p, slot))
        }
        PFrame::LayPick { .. } => "Power: lay 1 egg on each bird you pick (an egg can cost you points)".into(),
        PFrame::SeedSource { .. } => "Pay that [seed] from a Coal Tit-style cache instead of your supply?".into(),
        pf => format!("{pf:?}"),
    }
}

/// The step as a button label, in the context of the decision on top of `s`.
pub fn step_label(s: &GameState, mover: Seat, step: Step) -> String {
    let top = s.stack.top().copied();
    #[allow(unreachable_patterns)]
    match step {
        Step::Card(c) => {
            let n = card_name(c);
            match top {
                Some(Frame::ChooseAction) | Some(Frame::PlayPick { .. }) => format!("Play {n}"),
                Some(Frame::SetupDiscardBird { .. }) | Some(Frame::EndTurnDiscard { .. }) => format!("Discard {n}"),
                Some(Frame::FoodBonus { .. }) => format!("Discard {n} for a die"),
                Some(Frame::DrawCards { .. }) => format!("Take {n} from the tray"),
                Some(Frame::Power(PFrame::TuckHand { .. })) => format!("Tuck {n}"),
                Some(Frame::Power(PFrame::PoolDraw { .. })) => format!("Take {n} from the tray"),
                Some(Frame::Power(PFrame::PoolPick { .. })) => format!("Take {n}"),
                _ => n,
            }
        }
        Step::Bonus(b) => format!("Keep {}", bonus_name(b)),
        Step::Action(a) => {
            let mut t = action_name(a);
            t[..1].make_ascii_uppercase();
            t
        }
        Step::Habitat(h) => match top {
            Some(Frame::PlayHabitat { .. }) => format!("Play into {}", habitat(h)),
            Some(Frame::Power(PFrame::MoveBird { .. })) => format!("Move to {}", habitat(h)),
            _ => habitat(h).to_string(),
        },
        Step::Slot(h, c) => {
            let t = slot_text(s, mover, h, c as usize);
            match top {
                Some(Frame::PlayEggs { .. }) | Some(Frame::CardBonus { .. }) | Some(Frame::Power(PFrame::PickEgg { .. })) => {
                    format!("Remove an egg from {t}")
                }
                Some(Frame::LayEggs { .. })
                | Some(Frame::Power(PFrame::LayNest { .. } | PFrame::LaySome { .. } | PFrame::LayPick { .. })) => {
                    format!("Lay an egg on {t}")
                }
                Some(Frame::Power(PFrame::RepeatPick { .. })) => format!("Repeat {t}"),
                _ => t,
            }
        }
        Step::Food(f) => match top {
            Some(Frame::PlayFood { .. }) | Some(Frame::EggBonus { .. }) => format!("Pay {}", food(f)),
            Some(Frame::SetupDiscardFood { .. }) => format!("Discard {}", food(f)),
            Some(Frame::Power(PFrame::TradeGive { .. })) => format!("Give {}", food(f)),
            Some(Frame::Power(PFrame::GainChoice { .. })) | Some(Frame::Power(PFrame::TradeGet { .. })) => {
                format!("Gain {}", food(f))
            }
            _ => food(f).to_string(),
        },
        Step::Die(face, f) => {
            if face.foods().1.is_some() {
                format!("Take the {} die as {}", FACE_NAMES[face as usize], food(f))
            } else {
                format!("Take a {} die", food(f))
            }
        }
        Step::Reset => "Reroll the birdfeeder".into(),
        Step::Deck => "Draw from the deck".into(),
        Step::Seat(q) => format!("{} first", seat_name(q)),
        Step::Yes => match top {
            Some(Frame::Power(PFrame::GainAll { .. })) => "Reset the feeder first".into(),
            _ => "Yes".into(),
        },
        Step::No => match top {
            Some(Frame::Power(PFrame::GainAll { .. })) => "Take them now".into(),
            _ => "No".into(),
        },
        Step::Stop => match top {
            Some(Frame::SetupDiscardBird { .. }) => "Done discarding (keep the rest)".into(),
            Some(Frame::PlayPick { .. }) => "Don't play a bird".into(),
            Some(Frame::FoodBonus { .. }) | Some(Frame::EggBonus { .. }) | Some(Frame::CardBonus { .. }) => {
                "No bonus".into()
            }
            Some(Frame::TakeDice { .. }) | Some(Frame::LayEggs { .. }) | Some(Frame::DrawCards { .. }) => "Stop here".into(),
            _ => "Stop / skip".into(),
        },
        st => format!("{st:?}"),
    }
}

/// Where on the board a step can be clicked: a key the page matches against
/// `data-t` attributes. `None` = only the button list.
pub fn step_target(mover: Seat, step: Step) -> Option<String> {
    #[allow(unreachable_patterns)]
    Some(match step {
        Step::Card(c) => format!("card:{}", c.0),
        Step::Bonus(b) => format!("bonus:{}", b.0),
        Step::Action(a) => format!("act:{}:{a}", mover.0),
        Step::Habitat(h) => format!("hab:{}:{}", mover.0, h as u8),
        Step::Slot(h, c) => format!("slot:{}:{}:{c}", mover.0, h as u8),
        Step::Food(f) => format!("food:{}:{}", mover.0, f as u8),
        Step::Die(face, f) => format!("die:{}:{}", face as u8, f as u8),
        Step::Reset => "feeder".into(),
        Step::Deck => "deck".into(),
        Step::Seat(q) => format!("seat:{}", q.0),
        _ => return None,
    })
}

/// Is this decision's choice hidden from the other players? (Setup discards
/// and bonus keeps are simultaneous/private; a card tucked from hand is not
/// shown.) Used to keep the log honest in play mode.
pub fn step_is_private(s: &GameState, step: Step) -> bool {
    match (s.stack.top(), step) {
        (_, Step::Bonus(_)) => true,
        (Some(Frame::SetupDiscardBird { .. }), _) | (Some(Frame::SetupDiscardFood { .. }), _) => true,
        (Some(Frame::Power(PFrame::TuckHand { .. })), Step::Card(_)) => true,
        _ => false,
    }
}

/// A chance event about to be resolved with outcome `o`, as (text for
/// everyone who may see it, private-to seat, text for the others).
pub fn chance_text(before: &GameState, after: &GameState, o: Outcome) -> (String, Option<Seat>, String) {
    let top = before.stack.top().copied();
    let public = |t: String| (t.clone(), None, t);
    #[allow(unreachable_patterns)]
    match (top, o) {
        (Some(Frame::PickGoal { round }), _) => {
            let g = after.goals.get(round as usize).copied();
            public(format!("Round {} goal: {}", round + 1, g.map_or("?".into(), goal_text)))
        }
        (Some(Frame::PickFirst), Outcome::Seat(p)) => public(format!("{} goes first", seat_name(p))),
        (Some(Frame::RollFeeder), Outcome::Dice(d)) => public(format!("Birdfeeder rolled: {}", dice_text(&d))),
        (Some(Frame::RollOutside { p, .. }), Outcome::Dice(d)) => {
            public(format!("{} rolls the dice outside the feeder: {}", seat_name(p), dice_text(&d)))
        }
        (Some(Frame::DrawDeck { dest }), Outcome::Card(c)) => {
            let n = card_name(c);
            match dest {
                DrawDest::Hand(p) => (format!("{} draws {n} from the deck", seat_name(p)), Some(p), format!("{} draws a card from the deck", seat_name(p))),
                DrawDest::Deal(p) => (format!("{} is dealt {n}", seat_name(p)), Some(p), format!("{} is dealt a card", seat_name(p))),
                DrawDest::Tray(k) => public(format!("Tray slot {}: {n}", k + 1)),
                DrawDest::Tuck { p, slot } => (
                    format!("{} tucks {n} (from the deck) behind {}", seat_name(p), slot_idx_text(before, p, slot)),
                    Some(Seat(u8::MAX)),
                    format!("{} tucks a card from the deck behind {}", seat_name(p), slot_idx_text(before, p, slot)),
                ),
                DrawDest::Hunt { p, slot, below } => {
                    let w = bird(c).wingspan;
                    let ok = w < below;
                    public(format!(
                        "{} hunts with {}: reveals {n} ({w} cm) — {}",
                        seat_name(p),
                        slot_idx_text(before, p, slot),
                        if ok { "tucked" } else { "discarded" }
                    ))
                }
                DrawDest::Pool => public(format!("Pool: {n}")),
                d => public(format!("{d:?}: {n}")),
            }
        }
        (Some(Frame::DrawBonus { p, .. }), Outcome::Bonus(b)) => {
            (format!("{} gets bonus card {}", seat_name(p), bonus_name(b)), Some(p), format!("{} gets a bonus card", seat_name(p)))
        }
        (Some(f), o) => public(format!("{f:?} -> {o:?}")),
        (None, o) => public(format!("{o:?}")),
    }
}

pub fn dice_text(d: &[u8; N_FACES]) -> String {
    let mut v = Vec::new();
    for (i, &k) in d.iter().enumerate() {
        for _ in 0..k {
            v.push(FACE_NAMES[i]);
        }
    }
    if v.is_empty() {
        "nothing".into()
    } else {
        v.join(", ")
    }
}
