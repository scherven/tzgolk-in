//! Human-readable text for frames, steps, chance outcomes, goals and powers.
//!
//! Everything here has a generic fallback (the `Debug` text), so new frames,
//! steps or powers from later engine work still render — just less nicely
//! until a line is added here. The wildcard arms are deliberate.

use crate::data::powers::{CacheThen, GiveThen, OtherKind, PerDiscard, PlayPayment, PlusThen};
use crate::data::{self, bird, Goal, BONUS_CARDS};
use crate::frame::{DrawDest, Frame, Outcome, PlaySrc, RollUse, Step};
use crate::hum::{self, HFrame, HumMode};
use crate::ids::*;
use crate::power::promos::XFrame;
use crate::power::{self, DrawnMode, EggCond, EggThen, GainMode, PFrame, TrayKind};
use crate::state::{GameState, NO_BIRD, NO_HUM};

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
    if mask & 0x1f == 0x1f {
        "any food".into()
    } else {
        v.join("/")
    }
}

/// The power of a card as short readable text (`power_desc`). "None" for a
/// bird without a power (the page hides it). Falls back to the engine's
/// encoding (`Debug`, food masks spelled out) for an encoding not described.
pub fn power_text(c: CardId) -> String {
    let pw = power::power_of(c);
    if pw == crate::data::powers::Power::None {
        return "None".into();
    }
    if let Some(t) = power_desc(pw) {
        return t;
    }
    let d = format!("{:?}", pw);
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

// ---- small text helpers for prompts and labels --------------------------------

/// "1 card" / "3 cards".
fn count(n: impl Into<u32>, one: &str, many: &str) -> String {
    let n = n.into();
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The name of the bird on `p`'s mat slot index `i` ("this bird" off the mat).
fn bird_at(s: &GameState, p: Seat, i: u8) -> String {
    if i as usize >= 15 {
        return "this bird".into();
    }
    let (h, c) = power::slot_of(i);
    bird_hc(s, p, h, c as u8)
}

fn bird_hc(s: &GameState, p: Seat, h: Habitat, c: u8) -> String {
    let sl = s.player(p).slot(h, c as usize);
    if sl.bird == NO_BIRD {
        "this bird".into()
    } else {
        card16(sl.bird)
    }
}

/// Habitat bitmask (bit = `Habitat as u8`) as "forest/wetland".
fn habitat_mask(m: u8) -> String {
    if m & 7 == 7 {
        return "any habitat".into();
    }
    let v: Vec<&str> = (0..3).filter(|&i| m >> i & 1 == 1).map(|i| HABITAT_NAMES[i]).collect();
    v.join("/")
}

/// Nest bitmask as "bowl/cavity" ("any" for 0 or all).
fn nest_mask(m: u8) -> String {
    if m == 0 || m == u8::MAX {
        "any".into()
    } else {
        pd_nests(m)
    }
}

fn side(left: bool) -> &'static str {
    if left {
        "left"
    } else {
        "right"
    }
}

/// A habitat row index of a copy power (3: any habitat).
fn row_text(row: u8) -> String {
    if row < 3 {
        HABITAT_NAMES[row as usize].into()
    } else {
        "any habitat".into()
    }
}

/// Hummingbird groups (track columns).
pub const HUM_GROUP_NAMES: [&str; 5] = ["bee", "brilliant", "emerald", "mango", "topaz"];

fn hum_group(g: u8) -> &'static str {
    HUM_GROUP_NAMES.get(g as usize).copied().unwrap_or("?")
}

fn hum_groups(m: u8) -> String {
    let v: Vec<&str> = (0..5).filter(|&i| m >> i & 1 == 1).map(|i| HUM_GROUP_NAMES[i]).collect();
    v.join("/")
}

fn hum_name(id: u8) -> String {
    if (id as usize) < data::N_HUM {
        data::hum(id).name.to_string()
    } else {
        "a hummingbird".into()
    }
}

fn play_src_text(src: PlaySrc) -> String {
    let eggs = |d: u8| match d {
        255 => ", ignoring its egg cost".to_string(),
        0 => String::new(),
        d => format!(", with {} fewer", count(d, "egg", "eggs")),
    };
    match src {
        PlaySrc::Action => "Choose a bird to play".into(),
        PlaySrc::Extra(h) => format!("You may play another bird in {}", habitat(h)),
        PlaySrc::Paid(h, d) => format!("Play another bird in {}{}", habitat(h), eggs(d)),
        PlaySrc::Any => "You may play another bird (any habitat)".into(),
        PlaySrc::ExtraDisc(h, d) => format!("You may play another bird in {}{}", habitat(h), eggs(d)),
        PlaySrc::AnyDisc(d) => format!("You may play a bird in any habitat{}", eggs(d)),
        PlaySrc::Ignore(h, f) => {
            format!("You may play another bird in {}, ignoring 1 {} or 1 egg of its cost", habitat(h), food(f))
        }
        PlaySrc::ExtraFood(h, f) => {
            format!("You may play another bird in {}, ignoring 1 {} of its food cost", habitat(h), food(f))
        }
        PlaySrc::Column(c) => format!("You may play another bird in column {}", c + 1),
        PlaySrc::Plus(h, then, _) => {
            let t = match then {
                PlusThen::Brown => "then you may use its brown power",
                PlusThen::Bonus => "then draw 1 bonus card",
                PlusThen::LayBoth => "then lay 1 egg on both birds",
                PlusThen::CacheSpent => "then cache the food spent on it",
            };
            format!("You may play another bird in {}; {t}", habitat(h))
        }
        PlaySrc::Tray => "You may play a bird from the tray (paying its cost)".into(),
        PlaySrc::Drawn(..) => "You may play one of the drawn birds for free".into(),
    }
}

/// A power's description for an offer prompt: " — gain 1 seed ..." or "".
fn offer_desc(card: u16) -> String {
    if card == NO_BIRD {
        return String::new();
    }
    match power_desc(power::power_of(CardId(card))) {
        Some(t) => format!(" — {t}"),
        None => String::new(),
    }
}

fn roll_use_text(u: RollUse, mask: u8) -> String {
    let m = pd_mask(mask);
    match u {
        RollUse::PushLuck => format!("push your luck: each hit caches 1 {m}, a miss loses them"),
        RollUse::Cache1 => format!("cache 1 {m} if it shows"),
        RollUse::GainMayCache => format!("gain 1 {m} if it shows (you may cache it)"),
        RollUse::GainShown => "gain 1 food of a type shown".into(),
        RollUse::Rodents => "3 or more rodents in total wins".into(),
        RollUse::Opposite => "gain the foods on the rolled face and its opposite face".into(),
        RollUse::Plover => format!("roll until {m} shows (3 tries)"),
        RollUse::CacheEach => format!("cache 1 of each {m} shown"),
        RollUse::Puffin => "count fish over 3 rolls".into(),
    }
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
        Frame::PlayPick { src, .. } => play_src_text(src),
        Frame::PlayHabitat { card, .. } => format!("Choose a habitat for {}", card16(card)),
        Frame::PlayEggs { card, left, .. } => format!("Egg cost of {}: remove {left} more egg(s)", card16(card)),
        Frame::PlayFood { card, .. } => format!("Pay food for {}", card16(card)),
        Frame::PlayCards { card, used, .. } => format!(
            "Pay 1 more rodent of {}'s cost with a card from hand ({used} paid with cards so far), or pay the rest with food",
            card16(card)
        ),
        Frame::PlayIgnore { card, food: f, .. } => {
            format!("Playing {}: ignore 1 egg or 1 {} of its cost?", card16(card), food(f))
        }
        Frame::TakeDice { left, .. } => format!("Take {left} more die/dice from the birdfeeder"),
        Frame::FoodBonus { .. } => "Discard a bird card for one more die?".into(),
        Frame::LayEggs { left, .. } => format!("Lay {left} more egg(s)"),
        Frame::EggBonus { .. } => "Pay a food for one more egg?".into(),
        Frame::EggBonus2 { left, .. } => {
            format!("Mat bonus: discard a card or a food for 1 more egg ({left} more at most)")
        }
        Frame::DrawCards { left, .. } => format!("Draw {left} more card(s): tray or deck"),
        Frame::CardBonus { .. } => "Discard an egg for one more card?".into(),
        Frame::MatReset { row: Habitat::Forest, .. } => {
            "Mat bonus: discard a food to reroll the birdfeeder before gaining?".into()
        }
        Frame::MatReset { .. } => "Mat bonus: discard a food to replace the tray cards before drawing?".into(),
        Frame::OfferBrown { p, h, col } => {
            let sl = s.player(p).slot(h, col as usize);
            format!("Use the brown power of {}?{}", slot_text(s, p, h, col as usize), offer_desc(sl.bird))
        }
        Frame::AsideKeep { .. } => "Keep 1 of the cards held aside; the others are discarded".into(),
        Frame::EndTurnDiscard { .. } => format!("End of turn: discard {} card(s)", s.eot_discards),
        Frame::TealPick { .. } => "Round end: choose a round-end power to use, or skip the rest".into(),
        Frame::YellowPick { .. } => "Game end: choose a game-end power to use, or skip the rest".into(),
        Frame::Hum(hf) => hum_prompt(s, &hf),
        Frame::Power(pf) => power_prompt(s, &pf),
        f => format!("{f:?}"),
    }
}

fn hum_prompt(s: &GameState, hf: &HFrame) -> String {
    #[allow(unreachable_patterns)]
    match *hf {
        HFrame::Pick { habs, mode, groups, left, .. } => {
            let what = match mode {
                HumMode::Any => "a hummingbird action (attract to an empty space or return from a full one)",
                HumMode::Attract => "attracting a hummingbird",
                HumMode::Return => "returning a hummingbird",
            };
            let mut t = format!("Choose the hummingbird space ({}) for {what}", habitat_mask(habs));
            if groups & 0x1f != 0x1f {
                t += &format!(", {} only", hum_groups(groups));
            }
            if left > 1 {
                t += &format!(" ({left} actions to go)");
            }
            t
        }
        HFrame::Attract { h, groups, .. } => {
            let g = if groups & 0x1f != 0x1f { format!(" ({} only)", hum_groups(groups)) } else { String::new() };
            format!("Attract a hummingbird to your {} space{g}: from the top of a garden stack or the deck", habitat(h))
        }
        HFrame::Return { p, h, .. } => format!(
            "Return {} from your {} space to a garden stack",
            hum_name(s.player(p).hum[h as usize]),
            habitat(h)
        ),
        HFrame::Column { a, b, .. } => format!(
            "Hummingbird track: move up 1 in the {} column (returned) or the {} column (covered)",
            hum_group(a),
            hum_group(b)
        ),
        HFrame::Advance { .. } => "Hummingbird track: advance any 1 token by 1 space".into(),
        HFrame::Down { p, slot } => format!(
            "{}: move 1 of your hummingbird track tokens down 1 space, then tuck 2 cards from the deck behind it",
            bird_at(s, p, slot)
        ),
        hf => format!("{hf:?}"),
    }
}

fn power_prompt(s: &GameState, pf: &PFrame) -> String {
    // The power's bird by name, or "Power" when the frame names none.
    let b = |p: Seat, slot: u8| if slot as usize >= 15 { "Power".to_string() } else { bird_at(s, p, slot) };
    #[allow(unreachable_patterns)]
    match *pf {
        PFrame::FeederGain { p, mask, slot, mode, .. } => {
            let m = food_mask(mask);
            let head = if slot as usize >= 15 { "Power".to_string() } else { b(p, slot) };
            let tail = match mode {
                GainMode::Normal => "",
                GainMode::MayCache => " (you may then cache it on the bird)",
                GainMode::Cache => " and cache it on the bird",
                GainMode::CacheNoGain => " to cache on the bird",
                GainMode::Give => " (you may then give it away for eggs on the bird)",
                GainMode::CacheShare => " to cache on the bird; then every player gains 1 of that food",
            };
            format!("{head}: take a die ({m}) from the birdfeeder{tail}")
        }
        PFrame::CacheChoice { p, slot, food: f } => {
            format!("Cache the {} on {}? (No keeps it in your supply)", food(f), slot_idx_text(s, p, slot))
        }
        PFrame::GainChoice { left, mask, .. } => format!("Power: gain {left} food ({}) from the supply", food_mask(mask)),
        PFrame::PickEgg { then, .. } => {
            let t = match then {
                EggThen::Wild(n) => format!("gain {}", count(n, "food of your choice", "food of your choice")),
                EggThen::Draw2 => "draw 2 cards".into(),
                EggThen::Gain(f) => format!("gain 1 {}", food(f)),
            };
            format!("Power: discard an egg from one of your birds to {t}")
        }
        PFrame::LayNest { nests, second, .. } => {
            let n = if nests == u8::MAX || nests == 0 { "any".to_string() } else { format!("a {}-nest", nest_mask(nests)) };
            format!("Power: lay an egg on {n} bird{}", if second { " (then you may lay another on a different one)" } else { "" })
        }
        PFrame::TuckHand { p, slot, .. } => format!("Power: tuck a card from hand behind {}", slot_idx_text(s, p, slot)),
        PFrame::MoveBird { p, h, c } => format!("Power: move {} to another habitat", slot_text(s, p, h, c as usize)),
        PFrame::RepeatPick { h, predator, .. } => {
            format!("Power: choose a brown {}power in {} to repeat", if predator { "predator " } else { "" }, habitat(h))
        }
        PFrame::TradeGive { .. } => "Power: trade — give one food".into(),
        PFrame::TradeGet { gave, .. } => format!("Power: trade — take a food for your {}", food(gave)),
        PFrame::ChooseFirst { .. } => "Power: choose who gains first".into(),
        PFrame::GainAll { food: f, .. } => format!("Power: gain every {} die (reset the feeder first?)", food(f)),
        PFrame::PoolDraw { left, .. } => format!("Power: draw {left} more card(s) for the pool"),
        PFrame::PoolPick { owner, k } => {
            format!("{}: pick a card from the pool", seat_name(Seat((owner.0 + k) % s.n().max(1))))
        }
        PFrame::BonusKeep { .. } => "Power: keep one bonus card".into(),
        PFrame::OfferWhite { p, h, c } => {
            let sl = s.player(p).slot(h, c as usize);
            format!("Use the when-played power of {}?{}", slot_text(s, p, h, c as usize), offer_desc(sl.bird))
        }
        PFrame::OfferPink { q, slot, .. } => {
            let (h, c) = power::slot_of(slot);
            let sl = s.player(q).slot(h, c);
            format!("Use the pink power of {}?{}", slot_text(s, q, h, c), offer_desc(sl.bird))
        }
        PFrame::LaySome { p, slot, left, .. } => {
            format!("Power: lay up to {left} more egg(s) on {} (an egg can cost you points)", slot_idx_text(s, p, slot))
        }
        PFrame::LayPick { .. } => "Power: lay 1 egg on each bird you pick (an egg can cost you points)".into(),
        PFrame::SeedSource { .. } => "Pay that seed with a seed cached on a bird (Coal Tit style) instead of your supply?".into(),

        // ---- European ----
        PFrame::RemoveDie { .. } => "Power: remove 1 die from the birdfeeder".into(),
        PFrame::StealPick { p, mask, slot } => {
            let to = if slot as usize >= 15 { "your supply".to_string() } else { b(p, slot) };
            format!("Power: choose a player to take {} from (it goes to {to})", pd_one(mask))
        }
        PFrame::StealFood { q, mask, .. } => format!("Power: choose which food ({}) to take from {}", food_mask(mask), seat_name(q)),
        PFrame::AllGainPick { .. } => "Power: choose the food every player gains from the supply".into(),
        PFrame::CacheOnBirds { h, left, .. } => {
            format!("Power: cache 1 seed from the supply on a bird in {} ({left} more at most)", habitat(h))
        }
        PFrame::TrayPick { habs, .. } => format!("Power: take a tray bird that can live in {}", habitat_mask(habs)),
        PFrame::TuckBehind { h, left, draw, .. } => format!(
            "Power: tuck a card from hand behind a bird in {} ({left} more at most){}",
            habitat(h),
            if draw { "; draw 1 card per card tucked" } else { "" }
        ),
        PFrame::TuckCardTo { p, slot, .. } => format!("Choose the card from hand to tuck behind {}", b(p, slot)),
        PFrame::TuckSelf { p, slot, left, .. } => format!(
            "{}: tuck cards from hand behind it ({left} more at most), then draw 1 card per card tucked",
            b(p, slot)
        ),
        PFrame::DrawnPick { p, slot, tuck: true } => {
            format!("{}: choose a drawn card to tuck behind it (the rest go to your hand)", b(p, slot))
        }
        PFrame::DrawnPick { .. } => "Power: keep 1 of the drawn cards (the rest are discarded)".into(),
        PFrame::PayForPlay { pay, h, .. } => {
            let what = match pay {
                PlayPayment::AnyFood => "1 food",
                PlayPayment::Card => "1 card from hand",
                PlayPayment::Egg => "1 egg",
            };
            format!("Power: discard {what} to play another bird in {}", habitat(h))
        }
        PFrame::Sideways { p, h, c } => format!("Place {} sideways, covering 2 spaces?", slot_text(s, p, h, c as usize)),
        PFrame::BonusChoice { opts, .. } => {
            let mut v = Vec::new();
            if opts & 2 != 0 {
                v.push("gain 1 die");
            }
            if opts & 4 != 0 {
                v.push("lay 1 egg");
            }
            if opts & 8 != 0 {
                v.push("draw 1 card");
            }
            format!("Power: choose one: {}", v.join(", or "))
        }
        PFrame::TealHabitat { .. } => "Power: choose a habitat with birds and no eggs, to lay 1 egg on each bird there".into(),
        PFrame::LayEach { h, .. } => format!("Power: lay 1 egg on each bird in {} you pick", habitat(h)),
        PFrame::DiscardTuck { p, slot, mask, left, .. } => format!(
            "{}: discard {} ({left} more at most); tuck 1 card from the deck behind it for each",
            b(p, slot),
            pd_mask(mask)
        ),

        // ---- Oceania ----
        PFrame::ChooseOther { p, slot, kind } => {
            let k = match kind {
                OtherKind::BothGain(f) => format!("you both gain 1 {}", food(f)),
                OtherKind::LayDraw2 => "they lay 1 egg, you draw 2 cards".into(),
                OtherKind::BothDrawDeck => "you both draw 1 card from the deck".into(),
                OtherKind::BothLay => "you both lay 1 egg".into(),
                OtherKind::Galah => "they reset the birdfeeder and gain 1 seed; you tuck 2 cards from the deck".into(),
            };
            format!("{}: choose another player — {k}", b(p, slot))
        }
        PFrame::GainOrTrade { gain, give, get, .. } => {
            format!("Power: gain 1 {}, or discard 1 {} to gain 1 {}", food(gain), food(give), food(get))
        }
        PFrame::DiscardEach { p, slot, mask, left, per, .. } => {
            let t = match per {
                PerDiscard::Nectar => "gain 1 nectar".to_string(),
                PerDiscard::LayThis => "lay 1 egg on it".into(),
                PerDiscard::Draw => "draw 1 card".into(),
                PerDiscard::TuckDeck => "tuck 1 card from the deck behind it".into(),
                PerDiscard::Bonus => "draw 1 more bonus card".into(),
                PerDiscard::Bonus2 => "draw 2 more bonus cards".into(),
                PerDiscard::TuckDeckDie => "tuck 1 card from the deck behind it (then 1 die if any)".into(),
            };
            let more = if left < 100 { format!(" ({left} more at most)") } else { String::new() };
            format!("{}: discard {}{more}; for each, {t}", b(p, slot), pd_mask(mask))
        }
        PFrame::ShareAsk { food: f, .. } => {
            format!("Power: gain every {} die and share half — reset the birdfeeder first, or take them now?", food(f))
        }
        PFrame::ShareGive { food: f, left, .. } => {
            format!("Power: choose a player to receive 1 {} ({left} left to give)", food(f))
        }
        PFrame::ConvertTuck { p, slot, food: f, left, .. } => format!(
            "{}: turn 1 gained {} into a card tucked from the deck behind it ({left} more at most)",
            b(p, slot),
            food(f)
        ),
        PFrame::CacheSome { p, slot, food: f, left } => format!(
            "{}: cache 1 more of the {} gained on it ({left} left; the rest stay in your supply)",
            b(p, slot),
            food(f)
        ),
        PFrame::LapwingPick { .. } => "Power: take a die of a food type you have not gained yet from this power".into(),
        PFrame::DrawnChoose { p, slot, mode } => match mode {
            DrawnMode::KeepGive => "Power: keep 1 of the drawn cards; the other goes to another player".into(),
            DrawnMode::Living(h) => format!(
                "{}: keep 1 drawn card that can live in {} (in hand or tucked); discard the rest",
                b(p, slot),
                habitat(h)
            ),
            DrawnMode::Any => format!("{}: keep 1 drawn card (in hand or tucked); discard the other", b(p, slot)),
        },
        PFrame::HandOrTuck { p, slot } => format!("Put the kept card in your hand, or tuck it behind {}?", b(p, slot)),
        PFrame::GiveCard { .. } => "Power: choose the player who gets the other drawn card".into(),
        PFrame::TrayPrep { .. } => "Power: before taking from the tray — reset it, refill it, or neither?".into(),
        PFrame::TrayNestPick { nests, .. } => format!("Power: take a tray bird with a {} nest", nest_mask(nests)),
        PFrame::TrayTuck { p, slot, kind } => {
            let k = match kind {
                TrayKind::Smallest => "the smallest wingspan".to_string(),
                TrayKind::Below(cm) => format!("wingspan under {cm} cm"),
                TrayKind::Any => "any card".into(),
                TrayKind::CostHas(m) => format!("its cost shows {}", pd_or(m)),
            };
            format!("{}: tuck a tray card behind it ({k})", b(p, slot))
        }
        PFrame::EggsForTucksPick { p, slot, nests } => format!(
            "{}: choose a {}-nest bird and discard all its eggs; tuck 1 card from the deck behind {} per egg",
            b(p, slot),
            nest_mask(nests),
            b(p, slot)
        ),
        PFrame::TuckSelfSeed { p, slot, left, .. } => format!(
            "{}: tuck cards from hand behind it ({left} more at most); if you tuck any, gain 1 seed",
            b(p, slot)
        ),
        PFrame::EggForWildOpt { h, mask, .. } => {
            format!("Power: discard 1 egg from a bird in {} for 1 {}?", habitat(h), pd_mask(mask))
        }
        PFrame::LayWhere { p, cond } => {
            let t = match cond {
                EggCond::Adjacent(sl) => format!("a bird next to {}", b(p, sl)),
                EggCond::Below(cm) => format!("a bird with wingspan under {cm} cm"),
                EggCond::Column(sl) => format!("another bird in {}'s column", b(p, sl)),
                EggCond::Over { nests, below, over, .. } => {
                    let mut t = "another bird".to_string();
                    if nests != 0 {
                        t += &format!(" with a {} nest", nest_mask(nests));
                    }
                    if below != 0 {
                        t += &format!(", wingspan under {below} cm");
                    }
                    if over > 0 {
                        t += &format!(" (up to {over} over its egg limit)");
                    }
                    t
                }
                EggCond::NoEggs => "a bird with no eggs".into(),
                EggCond::RowOther(sl) => format!("another bird in {}'s row", b(p, sl)),
                EggCond::Any => "any bird".into(),
            };
            format!("Power: lay 1 egg on {t}")
        }
        PFrame::CopyPick { p, h, c, left, row, .. } => format!(
            "{}: choose a brown power in your {} neighbour's {} to copy",
            bird_hc(s, p, h, c),
            side(left),
            habitat(row)
        ),
        PFrame::GiveFood { p, slot, food: f } => format!(
            "{}: give the {} to another player to lay up to 3 eggs on it, or keep it?",
            b(p, slot),
            food(f)
        ),
        PFrame::GiveNectarTo { p, slot } => format!("{}: choose the player who gets 1 nectar", b(p, slot)),
        PFrame::ParrotChoice { p, slot } => format!("{}: lay 2 eggs on it, or gain 2 dice?", b(p, slot)),
        PFrame::BonusDiscard1 { .. } => "Power: discard a bonus card to draw new ones?".into(),
        PFrame::BonusKeepN { left, .. } => format!("Power: keep {} of the drawn bonus cards; the rest are discarded", left),
        PFrame::BonusDiscardN { left, .. } => format!("Power: discard {} from hand", count(left, "bonus card", "bonus cards")),
        PFrame::BonusFromDiscard { .. } => "Power: take a bonus card from the bonus discard pile".into(),
        PFrame::ForestEggs { left, .. } => {
            format!("Power: discard {} from forest birds, then play a bird in grassland", count(left, "more egg", "more eggs"))
        }
        PFrame::CacheFromSupply { p, slot, mask, left, .. } => {
            format!("{}: cache {} from the supply on it ({left} more at most)", b(p, slot), pd_mask(mask))
        }

        // ---- Asia ----
        PFrame::DicePick { p, slot, k, picked, n, mask, use_, .. } => format!(
            "{}: roll {} — pick feeder dice to roll ({picked} of {k} picked; the rest come from outside the feeder); {}",
            b(p, slot),
            count(n, "die", "dice"),
            roll_use_text(use_, mask)
        ),
        PFrame::LuckMore { p, slot, k, .. } => format!(
            "{}: roll again or stop? ({} so far; a miss returns the food cached this turn)",
            b(p, slot),
            count(k, "roll", "rolls")
        ),
        PFrame::OwlMore { p, slot } => {
            format!("{}: draw another card, or stop and tuck the drawn cards behind it?", b(p, slot))
        }
        PFrame::DrawnDeal { p, slot, stage, to, .. } => match stage {
            0 => "Power: keep 1 of the drawn cards".into(),
            1 => format!("Power: tuck 1 of the drawn cards behind {}", b(p, slot)),
            2 => "Power: choose a player to give 1 of the drawn cards to".into(),
            _ => format!("Power: choose the drawn card to give to {}", seat_name(to)),
        },
        PFrame::DrawnTuckN { p, slot, left, .. } => format!(
            "{}: tuck {} of the drawn cards behind it; the rest go to your hand",
            b(p, slot),
            count(left, "more", "more")
        ),
        PFrame::ResourcePay { left, .. } => format!(
            "Power: discard {} (food from your supply, eggs, or cards from hand) to draw 2 bonus cards and keep 1",
            count(left, "more resource", "more resources")
        ),
        PFrame::CopyWhiteSeat { p, h, c } => {
            format!("{}: choose a neighbour whose when-played power to copy", bird_hc(s, p, h, c))
        }
        PFrame::CopyWhitePick { p, h, c, q } => {
            format!("{}: choose a bird of {} whose when-played power to copy", bird_hc(s, p, h, c), seat_name(q))
        }
        PFrame::BonusCopy { q, .. } => format!("Power: choose a bonus card of {} to copy", seat_name(q)),
        PFrame::ScoreBonus { p, slot, swap } => format!(
            "{}: choose a bonus card to score now{}",
            b(p, slot),
            if swap { " (it is then discarded)" } else { "" }
        ),
        PFrame::TailorNest { .. } => "Power: choose a nest type; then a group of birds with it to lay eggs on".into(),
        PFrame::TailorGroup { nest, .. } => {
            let n = NEST_ORDER.get(nest as usize).map_or("?", |&x| pd_nest(x));
            format!("Power: choose which group of {n}-nest birds")
        }
        PFrame::TrayDiscard { p, slot, .. } => {
            format!("{}: discard tray cards (the tray is refilled afterwards)", b(p, slot))
        }
        PFrame::RookPick { p, slot } => {
            format!("{}: cache a food from your supply on it, or tuck a card from hand behind it?", b(p, slot))
        }
        PFrame::MuniaPick { p, slot } => format!("{}: gain 1 seed, or tuck 1 card from the deck behind it?", b(p, slot)),
        PFrame::CrowCache { p, slot } => format!("{}: choose a food to cache from the supply on it", b(p, slot)),
        PFrame::MayTuck { p, slot } => format!("{}: tuck a card from hand behind it?", b(p, slot)),
        PFrame::CardForLay { p, slot } => {
            if slot as usize >= 15 {
                "Power: choose a card from hand to discard for 1 egg".into()
            } else {
                format!("{}: choose a card from hand to discard for 1 egg on it", b(p, slot))
            }
        }
        PFrame::GiveSeat { p, slot, lay } => format!(
            "{}: choose a player to give a card from hand to (then {})",
            b(p, slot),
            if lay { "lay 2 eggs on it" } else { "draw 2 cards" }
        ),
        PFrame::GiveHandCard { q, .. } => format!("Power: choose the card from hand to give to {}", seat_name(q)),
        PFrame::EggForCard { .. } => "Power: discard 1 egg to draw 1 card from the deck?".into(),
        PFrame::DiscardForEgg { food: f, .. } => format!("Power: discard 1 {} from your supply to lay 1 egg?", food(f)),
        PFrame::CacheOpt { h, food: f, .. } => format!("Power: cache 1 {} from the supply on a bird in {}?", food(f), habitat(h)),
        PFrame::HornbillTuck { h, food: f, .. } => format!(
            "Power: tuck a card from hand behind a bird in {}? (then you may cache 1 {})",
            habitat(h),
            food(f)
        ),
        PFrame::CardForFood { food: f, .. } => format!("Power: discard a card from hand to gain 1 {}?", food(f)),
        PFrame::CacheGain { p, slot, left, cache_left, mask, .. } => format!(
            "{}: gain {} {}; cache up to {cache_left} more of them on it (the rest go to your supply)",
            b(p, slot),
            left,
            pd_mask(mask)
        ),
        PFrame::CacheSpread { .. } => "Power: cache 1 food from the supply on one more of the chosen birds".into(),
        PFrame::BayOwlPick { p, slot, .. } => format!("{}: choose the next predator whose brown power to use", b(p, slot)),
        PFrame::MoveFish { p, slot } => format!("{}: move 1 cached fish from it to your supply?", b(p, slot)),
        PFrame::TuckUpTo { p, slot, left, n, need, then, .. } => {
            let mut t = format!("{}: tuck up to {} from hand behind it", b(p, slot), count(left, "more card", "more cards"));
            if n < need {
                t += &format!(" (at least {need} to count)");
            }
            if let Some(tb) = then {
                t += &format!("; if you do, {}", pd_tuck_benefit(tb));
            }
            t
        }
        PFrame::NeighborHabitat { p, h, c, left } => format!(
            "{}: choose the habitat on your {} neighbour's mat it moves to",
            bird_hc(s, p, h, c),
            side(left)
        ),

        // ---- Americas ----
        PFrame::CubeMove { p, h, c } => format!("{}: choose the habitat it moves to, with the action cube", bird_hc(s, p, h, c)),
        PFrame::RowPick { h, .. } => format!("Power: choose the next bird in {} whose brown power to use", habitat(h)),
        PFrame::CopySeat { p, h, c, row, .. } => format!(
            "{}: choose another player whose brown power ({}) to copy",
            bird_hc(s, p, h, c),
            row_text(row)
        ),
        PFrame::CopyAt { p, h, c, q, .. } => {
            format!("{}: choose a bird of {} whose brown power to copy", bird_hc(s, p, h, c), seat_name(q))
        }
        PFrame::PotooAsk { .. } => "Power: reset the birdfeeder before gaining invertebrate?".into(),
        PFrame::LimpkinPick { .. } => "Power: discard a card with invertebrate in its cost, from the tray or your hand".into(),
        PFrame::TuckSmall { p, slot, below } => {
            format!("{}: tuck a bird with wingspan under {below} cm from hand behind it", b(p, slot))
        }
        PFrame::GrackleStart { p, slot } => {
            format!("{}: tuck 1 card from the deck, or up to 3 from hand, behind it?", b(p, slot))
        }
        PFrame::IbisPrep { .. } => "Power: reset the tray first?".into(),
        PFrame::ScreamerPick { p, slot } => format!(
            "{}: tuck a card from hand behind it, or discard a tucked card to draw 3?",
            b(p, slot)
        ),
        PFrame::CachedPick { p, slot } => {
            format!("{}: choose a bird to discard 1 cached food from (for eggs on it)", b(p, slot))
        }
        PFrame::CachedFood { p, from, .. } => format!("Power: choose which cached food to discard from {}", b(p, from)),
        PFrame::FirewoodDir { p, slot } => {
            format!("{}: move eggs onto it from your other birds, or off it onto them?", b(p, slot))
        }
        PFrame::FirewoodMove { p, slot, into, left, .. } => {
            if into {
                format!("Power: choose a bird to move 1 egg from onto {} ({left} more at most)", b(p, slot))
            } else {
                format!("Power: choose a bird to move 1 egg onto from {} ({left} more at most)", b(p, slot))
            }
        }
        PFrame::PayForEgg { p, slot } => format!("{}: discard 1 more seed for 1 egg on it?", b(p, slot)),
        PFrame::EggDraw { stage, .. } => {
            if stage == 0 {
                "Power: discard an egg to draw cards".into()
            } else {
                "Power: discard a second egg to draw more cards?".into()
            }
        }
        PFrame::CardsForCards { left, .. } => format!(
            "Power: discard cards from hand ({left} more at most), then draw 1 card per card discarded"
        ),
        PFrame::TrayLargest { .. } => "Power: take the tray bird with the largest wingspan".into(),
        PFrame::JacanaTake { .. } => "Power: take a tray card in exchange for a card from hand?".into(),
        PFrame::JacanaGive { took, .. } => {
            format!("Power: choose the card from hand to put in the tray in place of {}", card16(took))
        }
        PFrame::FoodPick { oilbird, .. } => {
            if oilbird {
                "Power: choose a food type (every player without it gains 1)".into()
            } else {
                "Power: choose a food type to gain".into()
            }
        }
        PFrame::GiveForTwo { food: f, .. } => format!("Power: choose a player to give 1 {} to (you then gain 2)", food(f)),
        PFrame::DrawnTuckSome { p, slot, .. } => {
            format!("{}: tuck a drawn card behind it? (the rest go to your hand)", b(p, slot))
        }
        PFrame::DrawnKeepN { left, .. } => {
            format!("Power: keep {} of the drawn cards; the rest are discarded", count(left, "more", "more"))
        }
        PFrame::DrawnTuckOpt { p, slot } => {
            format!("{}: tuck 1 of the remaining drawn cards behind it? (the rest are discarded)", b(p, slot))
        }
        PFrame::WarblerKeep { q, owner } => format!(
            "{}: keep 1 of your 2 drawn cards; the other goes to {}",
            seat_name(q),
            seat_name(owner)
        ),
        PFrame::WarblerFinal { left, .. } => {
            format!("Power: keep {} of the drawn and given cards; the rest are discarded", count(left, "more", "more"))
        }
        PFrame::BonusDraft { owner, k } => format!(
            "{}: keep 1 of the revealed bonus cards",
            seat_name(Seat((owner.0 + k) % s.n().max(1)))
        ),
        PFrame::EggOrCard { p, slot, left } => {
            format!("{}: lay 1 egg on it or draw 1 card ({left} left)", b(p, slot))
        }
        PFrame::AdjTuck { p, slot, .. } => format!(
            "{}: choose an adjacent bird to tuck a card from hand behind (draw 1 card per tuck at the end)",
            b(p, slot)
        ),
        PFrame::Promo(x) => promo_prompt(s, &x),
        pf => format!("{pf:?}"),
    }
}

fn give_then_text(t: GiveThen) -> &'static str {
    match t {
        GiveThen::TuckLay => "tuck 1 card from the deck and lay 1 egg on it",
        GiveThen::Lay2 => "lay 2 eggs on it",
    }
}

fn promo_prompt(s: &GameState, x: &XFrame) -> String {
    let b = |p: Seat, slot: u8| if slot as usize >= 15 { "Power".to_string() } else { bird_at(s, p, slot) };
    #[allow(unreachable_patterns)]
    match *x {
        XFrame::MayCopy { p, h, c, card, .. } => format!(
            "{}: copy the brown power of {}?{}",
            bird_hc(s, p, h, c),
            card16(card),
            offer_desc(card)
        ),
        XFrame::TrayCopyPick { p, h, c, .. } => format!(
            "{}: discard a tray bird with a brown power, to use that power",
            bird_hc(s, p, h, c)
        ),
        XFrame::CardNest { .. } => "Power: discard a card from hand; then lay up to 2 eggs on a bird with its nest type".into(),
        XFrame::Lay2On { nests, .. } => {
            if nests == 0 || nests == u8::MAX {
                "Power: lay up to 2 eggs on any 1 bird".into()
            } else {
                format!("Power: lay up to 2 eggs on a bird with a {} nest", nest_mask(nests))
            }
        }
        XFrame::AdjPick { p, h, c } => format!("{}: choose an adjacent bird whose brown power to use", bird_hc(s, p, h, c)),
        XFrame::FalconPick { p, slot } => format!(
            "{}: tuck a small tray bird behind it, or cache 1 rodent from the birdfeeder on it?",
            b(p, slot)
        ),
        XFrame::TanagerAsk { .. } => "Power: reset the birdfeeder first?".into(),
        XFrame::TanagerGain { .. } => {
            "Power: take a die giving invertebrate or fruit you have not gained yet (or reset the birdfeeder)".into()
        }
        XFrame::JayCache { p, slot } => format!("{}: cache a food from your supply on it?", b(p, slot)),
        XFrame::LayOrDraw { .. } => "Power: all players lay 1 egg, or all players draw 1 card?".into(),
        XFrame::LookKeep { p, slot, stage, .. } => match stage {
            0 => format!("{}: keep 1 of the drawn cards, or tuck 1 behind it?", b(p, slot)),
            1 => "Power: choose the drawn card to keep".into(),
            2 => format!("Power: choose the drawn card to tuck behind {}", b(p, slot)),
            _ => "Power: choose the drawn card to put on top of the deck".into(),
        },
        XFrame::TopOrder { .. } => "Power: put the drawn cards back on the deck — choose the next one (top first)".into(),
        XFrame::TrayTuckN { p, slot, left, .. } => {
            format!("{}: tuck tray cards behind it ({left} more at most)", b(p, slot))
        }
        XFrame::PayOf { mask, left, .. } => format!("Power: pay {} more {}", left, pd_mask(mask)),
        XFrame::GullCache { p, slot } => {
            format!("{}: choose a food of the top discard's cost to cache on it", b(p, slot))
        }
        XFrame::PintailMore { left, .. } => format!(
            "Power: discard the drawn card to draw again ({}), or keep it?",
            count(left, "more try", "more tries")
        ),
        XFrame::TrayCostPick { mask, .. } => format!("Power: take a tray bird whose cost shows {}", pd_or(mask)),
        XFrame::GiveFoodPick { p, slot, mask, then } => format!(
            "{}: choose a food ({}) to give to another player; then {}",
            b(p, slot),
            food_mask(mask),
            give_then_text(then)
        ),
        XFrame::GiveFoodSeat { food: f, .. } => format!("Power: choose the player who gets your {}", food(f)),
        XFrame::TuckCol { col, .. } => {
            format!("Power: choose a bird in column {} to tuck a card from hand behind", col + 1)
        }
        XFrame::TuckColCard { p, slot, .. } => format!("Power: choose the card from hand to tuck behind {}", b(p, slot)),
        XFrame::CacheForPick { p, slot, mask, then } => {
            let t = match then {
                CacheThen::LayThis => "lay 1 egg on it".to_string(),
                CacheThen::LayIn(h) => format!("lay 1 egg on a bird in {}", habitat(h)),
                CacheThen::Draw => "draw 1 card".into(),
            };
            format!("{}: cache a food ({}) from your supply on it; then {t}", b(p, slot), food_mask(mask))
        }
        XFrame::LayIn { h, .. } => format!("Power: lay 1 egg on a bird in {}", habitat(h)),
        XFrame::ResetAsk { mask, .. } => format!("Power: reset the birdfeeder first? (then gain 1 {})", pd_mask(mask)),
        XFrame::EiderPick { p, slot } => format!("Power: choose an adjacent bird to move 1 egg to from {}", b(p, slot)),
        XFrame::PairPick { .. } => "Power: take a die whose face shows on 2 or more dice (or reset the birdfeeder)".into(),
        XFrame::EggForOpt { food: f, .. } => format!("Power: discard 1 egg from a bird for 1 {}?", food(f)),
        XFrame::TuckCopyPick { p, h, c, .. } => format!(
            "{}: tuck a bird with a brown power from hand behind it, and use that power",
            bird_hc(s, p, h, c)
        ),
        XFrame::RefillAsk { .. } => "Power: refill the tray first?".into(),
        XFrame::TrayTotalPick { p, slot, total, .. } => format!(
            "{}: tuck tray birds behind it while their total wingspan stays under 45 cm (now {total} cm)",
            b(p, slot)
        ),
        XFrame::LuckAsk { p, slot } => format!("{}: draw another card?", b(p, slot)),
        XFrame::ResPay { p, slot } => format!("{}: discard a food, an egg or a card", b(p, slot)),
        XFrame::BonusScoreKeep { p, slot } => {
            format!("{}: choose the bonus card to keep; the other is scored now", b(p, slot))
        }
        XFrame::BonusScorePick { p, slot } => {
            format!("{}: choose the bonus card to score now (all are then discarded)", b(p, slot))
        }
        XFrame::WhipKeep { .. } => "Power: keep 1 bonus card, or pay 2 food to keep both?".into(),
        XFrame::ChickenKeep { .. } => "Power: choose the bonus card to keep; the other is shared by all players".into(),
        XFrame::RailDiscard { .. } => "Power: discard cards from hand, then draw 1 more than you discarded".into(),
        XFrame::TuckBonus { p, slot, left, .. } => format!(
            "{}: tuck cards from hand behind it ({left} more at most); 1 bonus card per card tucked",
            b(p, slot)
        ),
        XFrame::BonusSwap { .. } => "Power: discard bonus cards, then draw 1 more than you discarded".into(),
        XFrame::BonusGive { stage, .. } => {
            if stage == 0 {
                "Power: choose the bonus card to keep".into()
            } else {
                "Power: choose the player who gets the other bonus card".into()
            }
        }
        XFrame::BonusPassPick { owner, k } => format!(
            "{}: pass 1 bonus card to the player on the left",
            seat_name(Seat((owner.0 + k) % s.n().max(1)))
        ),
        XFrame::PetrelGive { stage, b: bn, .. } => {
            if stage == 0 {
                "Power: give a bonus card to another player?".into()
            } else {
                format!("Power: choose the player who gets {}", bonus_name(BonusId(bn)))
            }
        }
        XFrame::BonusFish { p, slot, left, .. } => format!(
            "{}: discard bonus cards for 3 fish each ({left} more at most)",
            b(p, slot)
        ),
        XFrame::BonusCyc { left, .. } => format!("Power: discard a bonus card to draw a new one ({left} more at most)"),
        XFrame::SiskinGive { owner, slot, k, .. } => format!(
            "{}: give {} 1 food so they lay 2 eggs on their {}?",
            seat_name(Seat((owner.0 + k) % s.n().max(1))),
            seat_name(owner),
            b(owner, slot)
        ),
        XFrame::ShearSwap { .. } => "Power: discard a bonus card to draw 4 and keep 1?".into(),
        XFrame::BaliMore { left, .. } => format!(
            "Power: discard the drawn bonus card to draw another ({}), or keep it?",
            count(left, "more try", "more tries")
        ),
        XFrame::FishOwlPay { p, slot } => format!("{}: discard a bonus card for 3 fish on it?", b(p, slot)),
        XFrame::KeepPublic { .. } => "Power: keep 1 of the revealed bonus cards; the rest go back".into(),
        XFrame::QuailPick { .. } => "Power: choose a die face; remove the dice showing it from the birdfeeder".into(),
        XFrame::EggMove { p, left, from, .. } => {
            if from as usize >= 15 {
                format!("Power: choose a bird to move 1 egg from ({left} more at most)")
            } else {
                format!("Power: move the egg from {} onto which bird?", b(p, from))
            }
        }
        XFrame::JackdawCache { p, slot, left, .. } => format!(
            "{}: cache food from your supply on it ({left} more at most); 1 die for each",
            b(p, slot)
        ),
        XFrame::ColLay { .. } => "Power: lay 1 egg on a bird in your lowest filled column".into(),
        XFrame::TuckCount { p, slot, food: f } => format!(
            "{}: tuck a card from hand behind it; gain 1 {} per {} in its cost",
            b(p, slot),
            food(f),
            food(f)
        ),
        XFrame::PredPick { p, slot, .. } => format!("{}: choose the next predator whose power to use", b(p, slot)),
        XFrame::CopyYellowSeat { p, h, c } => {
            format!("{}: choose a player whose game-end power to copy", bird_hc(s, p, h, c))
        }
        XFrame::CopyYellowPick { p, h, c, q } => {
            format!("{}: choose a bird of {} whose game-end power to copy", bird_hc(s, p, h, c), seat_name(q))
        }
        XFrame::PinkCacheFood { q, slot } => format!("{}: choose a food from your supply to cache on it", b(q, slot)),
        XFrame::TrayTakeAny { .. } => "Power: take a tray card".into(),
        XFrame::FernAsk { p, slot } => format!("{}: discard the revealed card for 1 egg on it, or keep it?", b(p, slot)),
        XFrame::RowTuck { h, .. } => format!("Power: tuck a card from hand behind a bird in {}?", habitat(h)),
        XFrame::RowTuckCard { p, slot } => format!("Power: choose the card from hand to tuck behind {}", b(p, slot)),
        x => format!("{x:?}"),
    }
}

/// A Yes / No / Stop button, by its effect in the decision `top`; `None`
/// keeps the plain word (the prompt is a plain yes/no question).
fn control_label(s: &GameState, top: Option<Frame>, step: Step) -> Option<String> {
    use Step::{No, Stop, Yes};
    let t = |x: &str| Some(x.to_string());
    let Some(f) = top else { return None };
    #[allow(unreachable_patterns)]
    match (f, step) {
        (Frame::SetupDiscardBird { .. }, Stop) => t("Done discarding (keep the rest)"),
        (Frame::PlayPick { .. }, Stop) => t("Don't play a bird"),
        (Frame::FoodBonus { .. } | Frame::EggBonus { .. } | Frame::CardBonus { .. } | Frame::EggBonus2 { .. }, Stop) => {
            t("No bonus")
        }
        (Frame::MatReset { .. }, Stop) => t("Don't reset"),
        (Frame::TakeDice { .. } | Frame::LayEggs { .. } | Frame::DrawCards { .. }, Stop) => t("Stop here"),
        (Frame::PlayCards { .. }, Stop) => t("Pay the rest with food"),
        (Frame::PlayIgnore { .. }, Yes) => t("Ignore 1 egg"),
        (Frame::PlayIgnore { food: fd, .. }, No) => Some(format!("Ignore 1 {}", food(fd))),
        (Frame::OfferBrown { .. }, Yes) => t("Use the power"),
        (Frame::OfferBrown { .. }, No) => t("Skip it"),
        (Frame::TealPick { .. } | Frame::YellowPick { .. }, Stop) => t("Skip the rest"),
        (Frame::Hum(hf), Stop) => match hf {
            HFrame::Pick { .. } => t("No hummingbird action"),
            HFrame::Attract { .. } => t("Don't attract"),
            HFrame::Return { .. } => t("Don't return"),
            _ => t("Skip"),
        },
        (Frame::Power(pf), _) => power_control(s, pf, step),
        _ => None,
    }
}

fn power_control(_s: &GameState, pf: PFrame, step: Step) -> Option<String> {
    use Step::{No, Stop, Yes};
    let t = |x: &str| Some(x.to_string());
    #[allow(unreachable_patterns)]
    match (pf, step) {
        (PFrame::FeederGain { .. }, Stop) => t("Take nothing"),
        (PFrame::CacheChoice { .. }, Yes) => t("Cache it"),
        (PFrame::CacheChoice { .. }, No) => t("Keep it in your supply"),
        (PFrame::LayNest { .. } | PFrame::LayEach { .. } | PFrame::LayPick { .. } | PFrame::LaySome { .. }, Stop) => {
            t("Stop laying")
        }
        (PFrame::SeedSource { .. }, Yes) => t("Use a cached seed"),
        (PFrame::SeedSource { .. }, No) => t("Use your supply"),
        (PFrame::GainAll { .. } | PFrame::ShareAsk { .. }, Yes) => t("Take them now"),
        (PFrame::PoolPick { .. }, Stop) => t("Take nothing"),
        (PFrame::OfferPink { .. } | PFrame::OfferWhite { .. }, Yes) => t("Use the power"),
        (PFrame::OfferPink { .. } | PFrame::OfferWhite { .. }, No) => t("Skip it"),
        (PFrame::CacheOnBirds { .. } | PFrame::CacheFromSupply { .. } | PFrame::CacheSpread { .. }, Stop) => {
            t("Stop caching")
        }
        (PFrame::TuckBehind { .. } | PFrame::TuckSelf { .. } | PFrame::TuckSelfSeed { .. } | PFrame::TuckUpTo { .. }, Stop) => {
            t("Stop tucking")
        }
        (PFrame::AdjTuck { .. }, Stop) => t("Stop tucking"),
        (PFrame::Sideways { .. }, Yes) => t("Place it sideways"),
        (PFrame::Sideways { .. }, No) => t("Place it upright"),
        (PFrame::DiscardTuck { n, .. } | PFrame::DiscardEach { n, .. }, Stop) => {
            t(if n == 0 { "Discard nothing" } else { "Done discarding" })
        }
        (PFrame::ConvertTuck { .. } | PFrame::CacheSome { .. } | PFrame::CacheGain { .. }, Stop) => {
            t("Keep the rest in your supply")
        }
        (PFrame::LapwingPick { .. }, Stop) => t("Stop taking dice"),
        (PFrame::HandOrTuck { .. }, Yes) => t("Into your hand"),
        (PFrame::HandOrTuck { .. }, No) => t("Tuck it"),
        (PFrame::TrayPrep { .. }, Stop) => t("Neither"),
        (PFrame::EggsForTucksPick { .. }, Stop) => t("Don't discard eggs"),
        (PFrame::EggForWildOpt { .. } | PFrame::EggForCard { .. } | PFrame::DiscardForEgg { .. }, Stop) => {
            t("Don't discard")
        }
        (PFrame::GiveFood { .. }, Stop) => t("Keep it"),
        (PFrame::BonusDiscard1 { .. }, Stop) => t("Keep your bonus cards"),
        (PFrame::DicePick { .. }, Stop) => t("Roll now"),
        (PFrame::DicePick { .. }, No) => t("Don't use the power"),
        (PFrame::LuckMore { .. }, Yes) => t("Roll again"),
        (PFrame::LuckMore { .. }, No) => t("Stop and keep it"),
        (PFrame::OwlMore { .. }, Yes) => t("Draw another"),
        (PFrame::OwlMore { .. }, No) => t("Stop and tuck"),
        (PFrame::ResourcePay { .. }, Stop) => t("Don't pay"),
        (PFrame::CopyWhiteSeat { .. }, Stop) => t("Copy nothing"),
        (PFrame::ScoreBonus { .. }, Stop) => t("Score none"),
        (PFrame::TrayDiscard { n, .. }, Stop) => t(if n == 0 { "Discard none" } else { "Stop discarding" }),
        (PFrame::MayTuck { .. } | PFrame::HornbillTuck { .. }, Stop) => t("Don't tuck"),
        (PFrame::CacheOpt { .. }, Yes) => t("Cache it"),
        (PFrame::CacheOpt { .. }, No) => t("Don't cache"),
        (PFrame::CardForFood { .. }, Stop) => t("Don't discard"),
        (PFrame::BayOwlPick { .. } | PFrame::RowPick { .. }, Stop) => t("Stop activating"),
        (PFrame::MoveFish { .. }, Yes) => t("Move it to your supply"),
        (PFrame::MoveFish { .. }, No) => t("Leave it cached"),
        (PFrame::PotooAsk { .. }, Yes) => t("Reset the birdfeeder first"),
        (PFrame::PotooAsk { .. }, No) => t("Don't reset"),
        (PFrame::IbisPrep { .. }, Yes) => t("Reset the tray first"),
        (PFrame::IbisPrep { .. }, No) => t("Keep the tray"),
        (PFrame::ScreamerPick { .. }, Yes) => t("Discard a tucked card, draw 3"),
        (PFrame::FirewoodDir { .. }, Yes) => t("Move eggs onto it"),
        (PFrame::FirewoodDir { .. }, No) => t("Move eggs off it"),
        (PFrame::FirewoodMove { .. }, Stop) => t("Stop moving eggs"),
        (PFrame::PayForEgg { .. }, Yes) => t("Pay 1 seed for an egg"),
        (PFrame::PayForEgg { .. }, No) => t("Stop paying"),
        (PFrame::EggDraw { .. }, Stop) => t("No second egg"),
        (PFrame::CardsForCards { .. }, Stop) => t("Stop discarding"),
        (PFrame::JacanaTake { .. }, Stop) => t("No trade"),
        (PFrame::FoodPick { .. }, Stop) => t("Choose none"),
        (PFrame::DrawnTuckSome { .. }, Stop) => t("Keep the rest in hand"),
        (PFrame::DrawnTuckOpt { .. }, Stop) => t("Discard them all"),
        (PFrame::EggOrCard { .. }, Yes) => t("Lay an egg on it"),
        (PFrame::EggOrCard { .. }, No) => t("Draw a card"),
        (PFrame::EggOrCard { .. }, Stop) => t("Stop here"),
        (PFrame::Promo(x), _) => promo_control(x, step),
        _ => None,
    }
}

fn promo_control(x: XFrame, step: Step) -> Option<String> {
    use Step::{No, Stop, Yes};
    let t = |x: &str| Some(x.to_string());
    #[allow(unreachable_patterns)]
    match (x, step) {
        (XFrame::MayCopy { .. }, Yes) => t("Copy it"),
        (XFrame::MayCopy { .. }, No) => t("Don't copy"),
        (XFrame::TanagerAsk { .. } | XFrame::ResetAsk { .. }, Yes) => t("Reset the birdfeeder first"),
        (XFrame::TanagerAsk { .. } | XFrame::ResetAsk { .. }, No) => t("Don't reset"),
        (XFrame::TanagerGain { .. }, Stop) => t("Stop taking dice"),
        (XFrame::JayCache { .. }, Stop) => t("Don't cache"),
        (XFrame::LookKeep { .. }, Yes) => t("Keep one"),
        (XFrame::LookKeep { .. }, No) => t("Tuck one"),
        (XFrame::LookKeep { .. }, Stop) => t("Put them back"),
        (XFrame::TrayTuckN { .. } | XFrame::TuckCol { .. } | XFrame::TuckBonus { .. }, Stop) => t("Stop tucking"),
        (XFrame::RowTuck { .. }, Stop) => t("Don't tuck"),
        (XFrame::PintailMore { .. }, Yes) => t("Discard it, draw again"),
        (XFrame::PintailMore { .. }, No) => t("Keep it"),
        (XFrame::BaliMore { .. }, Yes) => t("Discard it, draw again"),
        (XFrame::BaliMore { .. }, No) => t("Keep it"),
        (XFrame::EggForOpt { .. }, Stop) => t("Don't discard"),
        (XFrame::RefillAsk { .. }, Yes) => t("Refill the tray first"),
        (XFrame::RefillAsk { .. }, No) => t("Don't refill"),
        (XFrame::TrayTotalPick { .. }, Stop) => t("Stop tucking"),
        (XFrame::LuckAsk { .. }, Yes) => t("Draw another"),
        (XFrame::LuckAsk { .. }, No) => t("Stop drawing"),
        (XFrame::WhipKeep { .. }, Yes) => t("Pay 2 food, keep both"),
        (XFrame::RailDiscard { n, .. }, Stop) => t(if n == 0 { "Discard none" } else { "Stop discarding" }),
        (XFrame::BonusSwap { n, .. }, Stop) => t(if n == 0 { "Discard none" } else { "Stop discarding" }),
        (XFrame::PetrelGive { .. }, Stop) => t("Give none"),
        (XFrame::BonusFish { .. } | XFrame::BonusCyc { .. }, Stop) => t("Stop discarding"),
        (XFrame::SiskinGive { .. }, Stop) => t("Don't give"),
        (XFrame::ShearSwap { .. } | XFrame::FishOwlPay { .. }, Stop) => t("Don't discard"),
        (XFrame::EggMove { .. }, Stop) => t("Stop moving eggs"),
        (XFrame::JackdawCache { .. }, Stop) => t("Stop caching"),
        (XFrame::ColLay { .. }, Stop) => t("Stop laying"),
        (XFrame::PredPick { .. }, Stop) => t("Stop activating"),
        (XFrame::FernAsk { .. }, Yes) => t("Discard it for an egg"),
        (XFrame::FernAsk { .. }, No) => t("Keep it"),
        _ => None,
    }
}

/// The step as a button label, in the context of the decision on top of `s`.
pub fn step_label(s: &GameState, mover: Seat, step: Step) -> String {
    let top = s.stack.top().copied();
    #[allow(unreachable_patterns)]
    match step {
        Step::Card(c) => {
            let n = card_name(c);
            use PFrame as P;
            use XFrame as X;
            let verb = match top {
                Some(Frame::ChooseAction) | Some(Frame::PlayPick { .. }) => "Play",
                Some(Frame::SetupDiscardBird { .. }) | Some(Frame::EndTurnDiscard { .. }) => "Discard",
                Some(Frame::FoodBonus { .. }) => return format!("Discard {n} for a die"),
                Some(Frame::EggBonus2 { .. }) => return format!("Discard {n} for an egg"),
                Some(Frame::PlayCards { .. }) => return format!("Pay a rodent with {n}"),
                Some(Frame::DrawCards { .. }) => return format!("Take {n} from the tray"),
                Some(Frame::AsideKeep { .. }) => "Keep",
                Some(Frame::Power(pf)) => match pf {
                    P::PoolDraw { .. } => return format!("Take {n} from the tray"),
                    P::PoolPick { .. } | P::TrayPick { .. } | P::TrayNestPick { .. } | P::TrayLargest { .. } => "Take",
                    P::JacanaTake { .. } => "Take",
                    P::TuckHand { .. }
                    | P::TuckCardTo { .. }
                    | P::TuckSelf { .. }
                    | P::TuckSelfSeed { .. }
                    | P::TuckUpTo { .. }
                    | P::TrayTuck { .. }
                    | P::MayTuck { .. }
                    | P::TuckSmall { .. }
                    | P::GrackleStart { .. }
                    | P::ScreamerPick { .. }
                    | P::DrawnTuckN { .. }
                    | P::DrawnTuckSome { .. }
                    | P::DrawnTuckOpt { .. }
                    | P::RookPick { .. } => "Tuck",
                    P::DrawnPick { tuck: true, .. } => "Tuck",
                    P::DrawnPick { .. } | P::DrawnChoose { .. } | P::DrawnKeepN { .. } | P::WarblerKeep { .. } => "Keep",
                    P::WarblerFinal { .. } => "Keep",
                    P::DrawnDeal { stage: 0, .. } => "Keep",
                    P::DrawnDeal { stage: 1, .. } => "Tuck",
                    P::DrawnDeal { .. } | P::GiveHandCard { .. } | P::JacanaGive { .. } => "Give",
                    P::CardForFood { .. }
                    | P::CardForLay { .. }
                    | P::CardsForCards { .. }
                    | P::TrayDiscard { .. }
                    | P::LimpkinPick { .. } => "Discard",
                    P::ResourcePay { .. } | P::PayForPlay { .. } => "Discard",
                    P::Promo(x) => match x {
                        X::TrayCopyPick { .. } | X::CardNest { .. } | X::RailDiscard { .. } | X::ResPay { .. } => "Discard",
                        X::FalconPick { .. }
                        | X::TrayTuckN { .. }
                        | X::TuckColCard { .. }
                        | X::TuckCopyPick { .. }
                        | X::TrayTotalPick { .. }
                        | X::TuckBonus { .. }
                        | X::TuckCount { .. }
                        | X::RowTuckCard { .. } => "Tuck",
                        X::LookKeep { stage: 2, .. } => "Tuck",
                        X::LookKeep { stage: 3, .. } | X::TopOrder { .. } => return format!("Put {n} on the deck"),
                        X::LookKeep { .. } => "Keep",
                        X::TrayCostPick { .. } | X::TrayTakeAny { .. } => "Take",
                        _ => return n,
                    },
                    _ => return n,
                },
                _ => return n,
            };
            format!("{verb} {n}")
        }
        Step::Bonus(b) => {
            let n = bonus_name(b);
            use XFrame as X;
            match top {
                Some(Frame::Power(PFrame::BonusDiscard1 { .. } | PFrame::BonusDiscardN { .. })) => format!("Discard {n}"),
                Some(Frame::Power(PFrame::BonusCopy { .. })) => format!("Copy {n}"),
                Some(Frame::Power(PFrame::ScoreBonus { .. })) => format!("Score {n}"),
                Some(Frame::Power(PFrame::Promo(x))) => match x {
                    X::BonusScorePick { .. } => format!("Score {n}"),
                    X::BonusSwap { .. } | X::BonusFish { .. } | X::BonusCyc { .. } | X::ShearSwap { .. } | X::FishOwlPay { .. } => {
                        format!("Discard {n}")
                    }
                    X::BonusPassPick { .. } => format!("Pass {n}"),
                    X::PetrelGive { .. } => format!("Give {n}"),
                    _ => format!("Keep {n}"),
                },
                _ => format!("Keep {n}"),
            }
        }
        Step::Action(a) => match top {
            Some(Frame::Power(PFrame::TailorNest { .. })) => {
                let n = NEST_ORDER.get(a as usize).map_or("?", |&x| pd_nest(x));
                format!("{}{} nests", n[..1].to_ascii_uppercase(), &n[1..])
            }
            Some(Frame::Power(PFrame::ParrotChoice { .. })) => {
                if a == 2 { "Lay 2 eggs".into() } else { "Gain 2 dice".into() }
            }
            Some(Frame::Power(PFrame::BonusChoice { .. })) => match a {
                1 => "Gain 1 die".into(),
                2 => "Lay 1 egg".into(),
                _ => "Draw 1 card".into(),
            },
            Some(Frame::Power(PFrame::Promo(XFrame::LayOrDraw { .. }))) => {
                if a == 2 { "All players lay 1 egg".into() } else { "All players draw 1 card".into() }
            }
            _ => {
                let mut t = action_name(a);
                t[..1].make_ascii_uppercase();
                t
            }
        },
        Step::Habitat(h) => match top {
            Some(Frame::PlayHabitat { .. }) => format!("Play into {}", habitat(h)),
            Some(Frame::Power(PFrame::MoveBird { .. } | PFrame::CubeMove { .. })) => format!("Move to {}", habitat(h)),
            Some(Frame::Power(PFrame::NeighborHabitat { .. })) => format!("Move to their {}", habitat(h)),
            Some(Frame::Power(PFrame::TealHabitat { .. })) => format!("Lay eggs in {}", habitat(h)),
            Some(Frame::Hum(HFrame::Pick { mode, .. })) => {
                let id = s.player(mover).hum[h as usize];
                if id != NO_HUM && mode != HumMode::Attract {
                    format!("Return {} from {}", hum_name(id), habitat(h))
                } else {
                    format!("Attract to the {} space", habitat(h))
                }
            }
            _ => habitat(h).to_string(),
        },
        Step::Slot(h, c) => {
            let t = slot_text(s, mover, h, c as usize);
            use PFrame as P;
            match top {
                Some(Frame::PlayEggs { .. })
                | Some(Frame::CardBonus { .. })
                | Some(Frame::Power(
                    P::PickEgg { .. }
                    | P::EggForCard { .. }
                    | P::EggForWildOpt { .. }
                    | P::ForestEggs { .. }
                    | P::EggDraw { .. }
                    | P::PayForPlay { .. }
                    | P::ResourcePay { .. }
                    | P::Promo(XFrame::EggForOpt { .. } | XFrame::ResPay { .. }),
                )) => format!("Remove an egg from {t}"),
                Some(Frame::LayEggs { .. })
                | Some(Frame::Power(
                    P::LayNest { .. }
                    | P::LaySome { .. }
                    | P::LayPick { .. }
                    | P::LayEach { .. }
                    | P::LayWhere { .. }
                    | P::Promo(XFrame::Lay2On { .. } | XFrame::LayIn { .. } | XFrame::ColLay { .. }),
                )) => format!("Lay an egg on {t}"),
                Some(Frame::Power(P::RepeatPick { .. })) => format!("Repeat {t}"),
                Some(Frame::PlayHabitat { .. }) => format!("Play on {t}"),
                Some(Frame::TealPick { .. } | Frame::YellowPick { .. }) => format!("Use {t}"),
                Some(Frame::Power(P::TailorGroup { .. })) => format!("Lay on the group with {t}"),
                Some(Frame::Power(
                    P::BayOwlPick { .. } | P::RowPick { .. } | P::Promo(XFrame::AdjPick { .. } | XFrame::PredPick { .. }),
                )) => format!("Activate {t}"),
                Some(Frame::Power(
                    P::CopyPick { .. } | P::CopyAt { .. } | P::CopyWhitePick { .. } | P::Promo(XFrame::CopyYellowPick { .. }),
                )) => format!("Copy {t}"),
                Some(Frame::Power(
                    P::TuckBehind { .. } | P::HornbillTuck { .. } | P::AdjTuck { .. } | P::Promo(XFrame::TuckCol { .. } | XFrame::RowTuck { .. }),
                )) => format!("Tuck behind {t}"),
                Some(Frame::Power(P::CacheOnBirds { .. })) => format!("Cache on {t}"),
                Some(Frame::Power(P::EggsForTucksPick { .. })) => format!("Discard the eggs of {t}"),
                Some(Frame::Power(P::CachedPick { .. })) => format!("Discard food cached on {t}"),
                Some(Frame::Power(P::FirewoodMove { into: true, .. })) => format!("Take an egg from {t}"),
                Some(Frame::Power(P::FirewoodMove { .. })) => format!("Move an egg onto {t}"),
                Some(Frame::Power(P::Promo(XFrame::EiderPick { .. }))) => format!("Move the egg to {t}"),
                Some(Frame::Power(P::Promo(XFrame::EggMove { from, .. }))) => {
                    if from as usize >= 15 { format!("Take an egg from {t}") } else { format!("Move it onto {t}") }
                }
                _ => t,
            }
        }
        Step::Food(f) => {
            use PFrame as P;
            use XFrame as X;
            match top {
                Some(Frame::PlayFood { .. }) | Some(Frame::EggBonus { .. }) => format!("Pay {}", food(f)),
                Some(Frame::SetupDiscardFood { .. }) => format!("Discard {}", food(f)),
                Some(Frame::EggBonus2 { .. }) => format!("Discard {} for an egg", food(f)),
                Some(Frame::CardBonus { .. }) => format!("Discard {} for a card", food(f)),
                Some(Frame::MatReset { .. }) => format!("Discard {} to reset", food(f)),
                Some(Frame::Power(pf)) => match pf {
                    P::TradeGive { .. } => format!("Give {}", food(f)),
                    P::GainChoice { .. } | P::TradeGet { .. } | P::AllGainPick { .. } | P::MuniaPick { .. } | P::FoodPick { .. } => {
                        format!("Gain {}", food(f))
                    }
                    P::GainOrTrade { gain, give, .. } => {
                        if f == gain { format!("Gain {}", food(f)) } else { format!("Discard {} for {}", food(give), food(f)) }
                    }
                    P::StealFood { .. } => format!("Take {}", food(f)),
                    P::CachedFood { .. } => format!("Discard cached {}", food(f)),
                    P::DiscardTuck { .. } | P::DiscardEach { .. } | P::DiscardForEgg { .. } | P::PayForPlay { .. } | P::ResourcePay { .. } => {
                        format!("Discard {}", food(f))
                    }
                    P::ConvertTuck { .. } => format!("Convert 1 {}", food(f)),
                    P::CacheSome { .. } | P::CacheFromSupply { .. } | P::CrowCache { .. } | P::RookPick { .. } | P::CacheSpread { .. } => {
                        format!("Cache {}", food(f))
                    }
                    P::CacheGain { .. } => format!("Gain and cache {}", food(f)),
                    P::Promo(x) => match x {
                        X::PayOf { .. } => format!("Pay {}", food(f)),
                        X::ResPay { .. } => format!("Discard {}", food(f)),
                        X::GiveFoodPick { .. } | X::SiskinGive { .. } => format!("Give {}", food(f)),
                        X::FalconPick { .. } => format!("Cache {} from the birdfeeder", food(f)),
                        _ => format!("Cache {}", food(f)),
                    },
                    _ => food(f).to_string(),
                },
                _ => food(f).to_string(),
            }
        }
        Step::Die(face, f) => {
            let what = if face.foods().1.is_some() {
                format!("the {} die as {}", FACE_NAMES[face as usize], food(f))
            } else {
                let fd = food(f);
                format!("{} {fd} die", if fd.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" })
            };
            match top {
                Some(Frame::Power(PFrame::DicePick { .. })) => format!("Roll {what}"),
                Some(Frame::Power(PFrame::RemoveDie { .. })) => format!("Remove {what}"),
                Some(Frame::Power(PFrame::Promo(XFrame::QuailPick { .. }))) => {
                    format!("Remove the {} dice", FACE_NAMES[face as usize])
                }
                _ => format!("Take {what}"),
            }
        }
        Step::Reset => match top {
            Some(Frame::Power(PFrame::TrayPrep { .. })) => "Reset the tray".into(),
            Some(Frame::Power(PFrame::GainAll { .. } | PFrame::ShareAsk { .. })) => "Reset the birdfeeder first".into(),
            _ => "Reroll the birdfeeder".into(),
        },
        Step::Deck => match top {
            Some(Frame::Power(PFrame::TrayPrep { .. })) => "Refill the tray".into(),
            Some(Frame::Power(PFrame::MuniaPick { .. } | PFrame::GrackleStart { .. })) => "Tuck 1 from the deck".into(),
            Some(Frame::Hum(HFrame::Attract { .. })) => "Draw from the hummingbird deck".into(),
            _ => "Draw from the deck".into(),
        },
        Step::Seat(q) => match top {
            Some(Frame::Power(PFrame::ChooseFirst { .. })) => format!("{} first", seat_name(q)),
            Some(Frame::Power(
                PFrame::ShareGive { .. }
                | PFrame::GiveFood { .. }
                | PFrame::GiveNectarTo { .. }
                | PFrame::GiveCard { .. }
                | PFrame::GiveSeat { .. }
                | PFrame::GiveForTwo { .. }
                | PFrame::DrawnDeal { .. }
                | PFrame::Promo(XFrame::GiveFoodSeat { .. } | XFrame::BonusGive { .. } | XFrame::PetrelGive { .. }),
            )) => format!("Give to {}", seat_name(q)),
            Some(Frame::Power(PFrame::StealPick { .. })) => format!("Take from {}", seat_name(q)),
            Some(Frame::Power(
                PFrame::CopySeat { .. } | PFrame::CopyWhiteSeat { .. } | PFrame::Promo(XFrame::CopyYellowSeat { .. }),
            )) => format!("Copy from {}", seat_name(q)),
            _ => format!("Choose {}", seat_name(q)),
        },
        Step::Yes | Step::No | Step::Stop => {
            if let Some(l) = control_label(s, top, step) {
                return l;
            }
            match step {
                Step::Yes => "Yes".into(),
                Step::No => "No".into(),
                _ => "Stop / skip".into(),
            }
        }
        Step::Garden(k) => match top {
            Some(Frame::Hum(HFrame::Return { .. })) => match hum::garden_top(s, k as usize) {
                Some(t) => format!("Return to garden {} (onto {})", k + 1, hum_name(t)),
                None => format!("Return to garden {} (empty)", k + 1),
            },
            _ => match hum::garden_top(s, k as usize) {
                Some(t) => format!("Attract {} ({}, garden {})", hum_name(t), hum_group(data::hum(t).group), k + 1),
                None => format!("Garden space {}", k + 1),
            },
        },
        Step::Group(g) => {
            let pos = s.player(mover).track.get(g as usize).copied().unwrap_or(0);
            match top {
                Some(Frame::Hum(HFrame::Down { .. })) => {
                    format!("Move the {} token down (space {pos})", hum_group(g))
                }
                _ => format!("Advance the {} token (space {pos} to {})", hum_group(g), pos + 1),
            }
        }
        st => format!("{st:?}"),
    }
}

/// Nests by `Nest as u8`.
const NEST_ORDER: [crate::data::Nest; 6] = [
    crate::data::Nest::Platform,
    crate::data::Nest::Bowl,
    crate::data::Nest::Cavity,
    crate::data::Nest::Ground,
    crate::data::Nest::Wild,
    crate::data::Nest::NoNest,
];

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
// ---- Power descriptions ------------------------------------------------------
//
// Needs no extra top-level `use` lines: everything from `crate::data::powers`,
// `crate::data::Nest` and `crate::frame::HuntTest` is imported inside the
// functions below. It relies on what describe.rs already has in scope:
// `use crate::ids::*;` (Food, Habitat) and the fns `food`, `habitat`, `food_mask`.

/// Food mask as a noun after a count: "food" for the wild mask (5 or 6
/// bits), else "invertebrate/seed".
fn pd_mask(mask: u8) -> String {
    if pd_is_any(mask) {
        "food".into()
    } else {
        food_mask(mask)
    }
}

fn pd_is_any(mask: u8) -> bool {
    use crate::data::powers::{ANY_FOOD, NECTAR};
    mask & ANY_FOOD & !NECTAR == ANY_FOOD & !NECTAR
}

/// "1 food" (wild mask) or "1 seed/fruit".
fn pd_one(mask: u8) -> String {
    if pd_is_any(mask) {
        "1 food".into()
    } else {
        format!("1 {}", food_mask(mask))
    }
}

/// "1 die" (wild mask) or "1 seed/fruit die".
fn pd_die(mask: u8) -> String {
    if pd_is_any(mask) {
        "1 die".into()
    } else {
        format!("1 {} die", food_mask(mask))
    }
}

/// Food mask as a condition: "invertebrate or rodent".
fn pd_or(mask: u8) -> String {
    let v: Vec<&str> = (0..N_FOOD).filter(|&i| mask >> i & 1 == 1).map(|i| FOOD_NAMES[i]).collect();
    match v.len() {
        0 => "nothing".into(),
        1 => v[0].into(),
        n => format!("{} or {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

fn pd_nest(n: crate::data::Nest) -> &'static str {
    use crate::data::Nest;
    match n {
        Nest::Platform => "platform",
        Nest::Bowl => "bowl",
        Nest::Cavity => "cavity",
        Nest::Ground => "ground",
        Nest::Wild => "star",
        Nest::NoNest => "no",
    }
}

/// Nest bitmask (bit = `Nest as u8`) as "bowl/cavity".
fn pd_nests(mask: u8) -> String {
    use crate::data::Nest;
    let all = [Nest::Platform, Nest::Bowl, Nest::Cavity, Nest::Ground, Nest::Wild, Nest::NoNest];
    let v: Vec<&str> = all.iter().filter(|&&n| mask >> (n as u8) & 1 == 1).map(|&n| pd_nest(n)).collect();
    v.join("/")
}

fn pd_n(n: u8, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn pd_cards(n: u8) -> String {
    pd_n(n, "card", "cards")
}

fn pd_eggs(n: u8) -> String {
    pd_n(n, "egg", "eggs")
}

fn pd_wild(n: u8) -> String {
    pd_n(n, "food of any type", "food of any type")
}

fn pd_side(left: bool) -> &'static str {
    if left {
        "left"
    } else {
        "right"
    }
}

fn pd_test(t: crate::frame::HuntTest) -> String {
    use crate::frame::HuntTest;
    match t {
        HuntTest::Below(cm) => format!("its wingspan is under {cm} cm"),
        HuntTest::Over(cm) => format!("its wingspan is over {cm} cm"),
        HuntTest::LivesIn(h) => format!("it can live in the {}", habitat(h)),
        HuntTest::CostHas(m) => format!("its food cost shows {}", pd_or(m)),
    }
}

fn pd_tuck_benefit(b: crate::data::powers::TuckBenefit) -> String {
    use crate::data::powers::TuckBenefit as TB;
    match b {
        TB::Draw => "draw 1 card".into(),
        TB::LayAny => "lay 1 egg on any of your birds".into(),
        TB::LayThis => "lay 1 egg on this bird".into(),
        TB::Gain(m) => format!("gain {} from the supply", pd_one(m)),
        TB::DrawAtEndOfTurn => "draw 1 card at the end of the turn".into(),
        TB::AllGain(f) => format!("all players gain 1 {} from the supply", food(f)),
        TB::Lay2ThisOthersLay1 => "lay up to 2 eggs on this bird, and each other player may lay 1 egg".into(),
        TB::Feeder(m) => format!("gain {} from the birdfeeder", pd_die(m)),
        TB::CopyRight => "copy a brown power on the mat of the player to your right".into(),
        TB::EachGains => "each player gains 1 die from the birdfeeder, starting with the player of your choice".into(),
        TB::DiscardTop => "take the top card of the discard pile".into(),
    }
}

/// A short readable description of a power encoding; `None` for one not mapped.
pub fn power_desc(pw: crate::data::powers::Power) -> Option<String> {
    use crate::data::powers::{
        BonusThen, CacheThen, DieCond, EachCond, GiveThen, HumKind, LookMode, NeighborThen, OtherKind, PerCount,
        PerDiscard, PlayPayment, PlayedCond, PlusThen, Power as P, RevealThen, Side, BEE, BRILLIANT, EMERALD, MANGO,
        TOPAZ,
    };
    let f = |x: Food| food(x);
    let h = |x: Habitat| habitat(x);
    let pred = |s: String| format!("{s} (predator)");
    let lay_action = "when another player takes the lay eggs action, ";
    let s: String = match pw {
        P::None => "no power".into(),

        // ---- core brown -----------------------------------------------------
        P::GainFeeder { mask, may_cache } => format!(
            "gain {} from the birdfeeder{}",
            pd_die(mask),
            if may_cache { "; you may cache it here" } else { "" }
        ),
        P::GainSupply { food: x, n } => format!("gain {n} {} from the supply", f(x)),
        P::AllGainSupply { food: x } => format!("all players gain 1 {} from the supply", f(x)),
        P::CacheSupply { food: x } => format!("cache 1 {} from the supply on this bird", f(x)),
        P::EggForWild { n } => {
            format!("discard 1 egg from another of your birds to gain {} from the supply", pd_wild(n))
        }
        P::FoodForTuck2 { food: x } => {
            format!("discard 1 {} to tuck 2 cards from the deck behind this bird", f(x))
        }
        P::EggForDraw2 => "discard 1 egg from any of your birds to draw 2 cards".into(),
        P::Draw { n } => format!("draw {}", pd_cards(n)),
        P::DrawThenDiscardEot { n } => {
            format!("draw {}; at the end of your turn, discard 1 card from your hand", pd_cards(n))
        }
        P::AllDrawDeck => "all players draw 1 card from the deck, starting with you".into(),
        P::EachGainFeeder => {
            "each player gains 1 die from the birdfeeder, starting with the player of your choice".into()
        }
        P::AllLay { nest } => format!(
            "all players lay 1 egg on a bird with a {0} nest; you may lay 1 more on another {0}-nest bird",
            pd_nest(nest)
        ),
        P::LayAny => "lay 1 egg on any of your birds".into(),
        P::LayThis => "lay 1 egg on this bird".into(),
        P::Hunt { below } => format!(
            "look at the top card of the deck: if its wingspan is under {below} cm tuck it here, else discard it"
        ),
        P::RollOutside { food: x } => format!(
            "roll all dice not in the birdfeeder: if any shows {0}, cache 1 {0} from the supply here",
            f(x)
        ),
        P::Move => "if this bird is the rightmost in its habitat, move it to another habitat".into(),
        P::RepeatBrown => "repeat a brown power of another bird in this habitat".into(),
        P::RepeatPredator => "repeat a predator power of another bird in this habitat".into(),
        P::Trade => "discard 1 food to gain 1 food of another type from the supply".into(),
        P::TuckThen(b) => format!("tuck a card from hand behind this bird; if you do, {}", pd_tuck_benefit(b)),
        P::FewestGainFeeder { h: x } => {
            format!("the player(s) with the fewest birds in their {} gain 1 die from the birdfeeder", h(x))
        }
        P::FewestDraw { h: x } => format!("the player(s) with the fewest birds in their {} draw 1 card", h(x)),

        // ---- core white -----------------------------------------------------
        P::GainAllFeeder { food: x } => format!("gain every {} die in the birdfeeder", f(x)),
        P::DraftPlayersPlusOne => "draw as many cards as players + 1; starting with you, each player keeps 1, and you keep the last".into(),
        P::DrawTray => "take all the cards in the tray".into(),
        P::LayEachNest { nest } => format!("lay 1 egg on each of your birds with a {} nest", pd_nest(nest)),
        P::BonusDraw2Keep1 => "draw 2 bonus cards and keep 1".into(),
        P::PlayAnother(Some(x)) => format!("play another bird in your {}", h(x)),
        P::PlayAnother(None) => "play another bird in this bird's habitat".into(),

        // ---- core pink ------------------------------------------------------
        P::PinkLayOnLayAction { nest, another } => format!(
            "{lay_action}lay 1 egg on {} bird with a {} nest",
            if another { "another" } else { "a" },
            pd_nest(nest)
        ),
        P::PinkShrike => {
            "when another player gains a rodent with the gain food action, cache 1 rodent from the supply here".into()
        }
        P::PinkPlayGain { h: x, food: y } => {
            format!("when another player plays a bird in their {}, gain 1 {} from the supply", h(x), f(y))
        }
        P::PinkPlayTuck { h: x } => {
            format!("when another player plays a bird in their {}, tuck 1 card from hand behind this bird", h(x))
        }
        P::PinkPredator => "when another player's predator succeeds, gain 1 die from the birdfeeder".into(),

        // ---- European -------------------------------------------------------
        P::CacheSpendable => {
            "gain 1 seed from the supply and cache it here; seed cached here may be spent as if in your supply".into()
        }
        P::ResetGain { mask } => format!("reset the birdfeeder; if you do, gain {} from it", pd_die(mask)),
        P::RemoveDieGainSeed => "remove any 1 die from the birdfeeder, then gain 1 seed from the supply".into(),
        P::Steal { mask, cache } => format!(
            "steal {} from another player's supply and {}; they gain 1 die from the birdfeeder",
            pd_one(mask),
            if cache { "cache it here" } else { "keep it" }
        ),
        P::GainAlreadyGained => "gain 1 food of a type you already gained this turn".into(),
        P::AllGainChosen => "choose a food type; all players gain 1 of it from the supply".into(),
        P::CacheOnForestBirds => "cache 1 seed from your supply on each of 1-5 birds in your forest".into(),
        P::DiscardForLay2 { food: x } => format!("discard 1 {}; if you do, lay 2 eggs on this bird", f(x)),
        P::LayColumn => "lay 1 egg on each bird in this column, this one included".into(),
        P::RollOutsideLay { food: x } => {
            format!("roll all dice not in the birdfeeder: if any shows {}, lay 1 egg on this bird", f(x))
        }
        P::RollOutsideEach { food: x } => format!(
            "roll all dice not in the birdfeeder: for each {0} rolled, gain 1 {0} and cache it here",
            f(x)
        ),
        P::TrayRefresh => "discard all tray cards and refill the tray; if you do, take 1 of the new cards".into(),
        P::TrayTakeLiving { h: x } => format!("take 1 tray card that can live in the {}", h(x)),
        P::DrawOthersDeck { n } => {
            format!("draw {}; every other player draws 1 card from the deck", pd_cards(n))
        }
        P::DrawAsidePerEmpty => "draw 1 card per empty space in this row and set them aside; at the end of your turn keep 1 and discard the rest".into(),
        P::TuckBehindBirds { max, draw } => format!(
            "tuck 1 card from hand behind each of up to {max} birds in this habitat{}",
            if draw { "; if you tucked any, draw 1 card" } else { "" }
        ),
        P::TuckPerCubes { h: x } => format!(
            "choose another player; for each action cube on their {}, tuck 1 card from hand behind this bird, then draw as many cards",
            h(x)
        ),
        P::DeckDraw2Tuck1 => "draw 2 cards from the deck; tuck 1 behind this bird and keep the other".into(),
        P::PayThenPlay { pay, h: x } => format!(
            "discard {}; if you do, play another bird in your {}",
            match pay {
                PlayPayment::AnyFood => "1 food",
                PlayPayment::Card => "1 card from hand",
                PlayPayment::Egg => "1 egg",
            },
            h(x)
        ),
        P::PlayOnTop => "you may play this bird on top of one of your birds instead of paying its costs".into(),
        P::PayRodentsWithCards => {
            "you may pay its rodent cost with cards from hand, tucked behind this bird".into()
        }
        P::Sideways => "played sideways across 2 spaces, paying the lower egg cost".into(),
        P::BonusThen(b) => format!(
            "draw 1 new bonus card, then {}",
            match b {
                BonusThen::Draw3Keep1 => "draw 3 cards, keep 1 and discard the others",
                BonusThen::Die => "gain 1 die from the birdfeeder",
                BonusThen::CardOrEgg => "draw 1 card or lay 1 egg on any bird",
                BonusThen::DieEggOrCard => "gain 1 die, lay 1 egg on any bird, or draw 1 card",
            }
        ),
        P::TealCubesLay { h: x } => {
            format!("choose another player; lay 1 egg on this bird per action cube on their {}", h(x))
        }
        P::TealCubesCache { h: x } => format!(
            "choose another player; per action cube on their {}, cache 1 food from the supply on any of your birds",
            h(x)
        ),
        P::TealCachePerPredator => {
            "choose a player; cache 1 rodent from the supply here per predator bird they have".into()
        }
        P::TealLayPerNest { nest } => {
            format!("lay 1 egg on this bird per other bird you have with a {} nest", pd_nest(nest))
        }
        P::TealLayHabitatNoEggs => "choose a habitat with no eggs; lay 1 egg on each bird there".into(),
        P::TealResetGainAll { food: x } => {
            format!("reset the birdfeeder; if you do, gain every {} die in it", f(x))
        }
        P::TealTuckDraw { max } => format!(
            "tuck up to {max} cards from hand behind this bird; draw 1 card per card tucked"
        ),
        P::TealDiscardTuck { mask } => format!(
            "discard up to 5 {}; tuck 1 card from the deck behind this bird for each",
            pd_mask(mask)
        ),
        P::TealPlayIfAllActions => "if you took all 4 types of action this round, play another bird".into(),
        P::CountsDouble => "counts double toward the end-of-round goal".into(),
        P::PinkLayOnLayActionNests { nests } => {
            format!("{lay_action}lay 1 egg on another bird with a {} nest", pd_nests(nests))
        }
        P::PinkFoodActionEot { mask } => format!(
            "when another player takes the gain food action, gain {} from the birdfeeder at the end of their turn",
            pd_die(mask)
        ),
        P::PinkTuckDeck => "when another player tucks a card, tuck 1 card from the deck behind this bird".into(),
        P::PinkTuckHandDrawEot => "when another player tucks a card, tuck 1 card from hand behind this bird, then draw 1 card at the end of their turn".into(),

        // ---- Oceania --------------------------------------------------------
        P::AllGainPlus { all, me } => {
            format!("all players gain 1 {} from the supply; you also gain 1 {}", f(all), f(me))
        }
        P::ChooseOther(k) => format!(
            "choose another player: {}",
            match k {
                OtherKind::BothGain(x) => format!("you both gain 1 {} from the supply", f(x)),
                OtherKind::LayDraw2 => "they lay 1 egg and you draw 2 cards".into(),
                OtherKind::BothDrawDeck => "you both draw 1 card from the deck".into(),
                OtherKind::BothLay => "you both lay 1 egg".into(),
                OtherKind::Galah => "they reset the birdfeeder and may gain 1 seed from it; you tuck 2 cards from the deck behind this bird".into(),
            }
        ),
        P::DiscardGain { give, get } => format!("discard 1 {}; if you do, gain 1 {} from the supply", f(give), f(get)),
        P::GainOrTrade { gain, give, get } => format!(
            "gain 1 {} from the supply, or discard 1 {} to gain 1 {}",
            f(gain),
            f(give),
            f(get)
        ),
        P::DiscardEach { mask, max, per } => {
            let what = if max == 255 { format!("any number of {}", pd_mask(mask)) } else { format!("up to {max} {}", pd_mask(mask)) };
            let each = match per {
                PerDiscard::Nectar => "gain 1 nectar from the supply",
                PerDiscard::LayThis => "lay 1 egg on this bird",
                PerDiscard::Draw => "draw 1 card",
                PerDiscard::TuckDeck | PerDiscard::TuckDeckDie => "tuck 1 card from the deck behind this bird",
                PerDiscard::Bonus => "draw 1 more bonus card",
                PerDiscard::Bonus2 => "draw 2 more bonus cards",
            };
            let tail = if per == PerDiscard::TuckDeckDie {
                "; if you discarded any, also gain 1 die from the birdfeeder"
            } else {
                ""
            };
            format!("discard {what}; for each, {each}{tail}")
        }
        P::NeighborHas { side, food: x, then } => format!(
            "if the player to your {} has {} in their supply, {}",
            match side {
                Side::Left => "left",
                Side::Right => "right",
                Side::Either => "left or right",
            },
            f(x),
            match then {
                NeighborThen::Gain => format!("gain 1 {} from the supply", f(x)),
                NeighborThen::Cache => format!("cache 1 {} from the supply on this bird", f(x)),
                NeighborThen::TuckDeck => "tuck 1 card from the deck behind this bird".into(),
            }
        ),
        P::GainAllShare { food: x } => format!(
            "gain every {} die in the birdfeeder; keep half (rounded up) and give the rest to the other players",
            f(x)
        ),
        P::NectarFor2Dice => "discard 1 nectar onto your forest's spent nectar space; if you do, gain 2 dice from the birdfeeder".into(),
        P::NectarPerSmallForest { below } => {
            format!("gain 1 nectar from the supply per bird in your forest with a wingspan under {below} cm")
        }
        P::ResetGainEachType => "reset the birdfeeder, then gain 1 of each food type shown on its dice".into(),
        P::Draw2KeepGive => "draw 2 cards from the deck; keep 1 and give the other to another player".into(),
        P::TrayNest { nests } => format!(
            "you may reset or refill the tray, then take 1 tray card with a {} or star nest",
            pd_nests(nests)
        ),
        P::ResetGainAllTuck { food: x } => format!(
            "reset the birdfeeder and gain every {} die in it; for each, you may instead tuck 1 card from the deck behind this bird",
            f(x)
        ),
        P::Look3KeepLiving { h: x } => format!(
            "look at 3 cards from the deck; keep 1 that can live in the {} in hand or tucked here, and discard the rest",
            h(x)
        ),
        P::DiscardPileDraw2 => "shuffle the discard pile and draw 2 cards from it; tuck 1 behind this bird or keep it, and discard the other".into(),
        P::TuckSmallestTray => "tuck the tray card with the smallest wingspan behind this bird".into(),
        P::DiscardTuckTray { food: x } => {
            format!("discard 1 {}; if you do, tuck any 1 tray card behind this bird", f(x))
        }
        P::TrayTuckBelow { below } => {
            pred(format!("tuck a tray card with a wingspan under {below} cm behind this bird"))
        }
        P::TuckDeckEachInRow { h: Some(x) } => {
            format!("tuck 1 card from the deck behind each bird in your {}", h(x))
        }
        P::TuckDeckEachInRow { h: None } => {
            "tuck 1 card from the deck behind each bird in this row, this one included".into()
        }
        P::EggsForTucks { nest } => format!(
            "discard all eggs from one of your birds with a {} nest; tuck twice that many cards from the deck behind this bird",
            pd_nest(nest)
        ),
        P::TuckUpTo3GainSeed => {
            "tuck up to 3 cards from hand behind this bird; if you tucked any, gain 1 seed from the supply".into()
        }
        P::Penguin => {
            "draw 5 cards from the deck and discard them; cache 1 fish here per fish in their food costs".into()
        }
        P::HuntX { test, cache } => pred(format!(
            "look at the top card of the deck: if {} tuck it here{}, else discard it",
            pd_test(test),
            match cache {
                Some(x) => format!(" and cache 1 {} from the supply here", f(x)),
                None => String::new(),
            }
        )),
        P::ResetGainGive => "reset the birdfeeder and gain 1 rodent from it; you may give it to another player to lay up to 3 eggs on this bird".into(),
        P::ResetGainAllMayCache { food: x } => format!(
            "reset the birdfeeder and gain every {} die in it; you may cache any of them here",
            f(x)
        ),
        P::ResetCache { mask, gain } => format!(
            "reset the birdfeeder, then {} {} from it{}",
            if gain { "gain" } else { "cache" },
            pd_one(mask),
            if gain { " and cache it here" } else { " here" }
        ),
        P::ResetGainPred { mask } => pred(format!("reset the birdfeeder, then gain {} from it", pd_one(mask))),
        P::AllEggForWild { h: x } => format!(
            "all players may discard 1 egg from a bird in their {} to gain 1 food of any type from the supply",
            h(x)
        ),
        P::LayAdjacent => "lay 1 egg on a bird adjacent to this one".into(),
        P::LayEachInRow { h: Some(x) } => format!("lay 1 egg on each bird in your {}", h(x)),
        P::LayEachInRow { h: None } => "lay 1 egg on each bird in this row, this one included".into(),
        P::LayPer2Eggs { h: x } => format!("lay 1 egg on this bird per 2 eggs in your {}", h(x)),
        P::LayEachWingspan { over, cm } => format!(
            "lay 1 egg on each of your birds with a wingspan {} {cm} cm",
            if over { "over" } else { "under" }
        ),
        P::Copy { left, row } => format!(
            "copy a brown power of a bird in the {} of the player to your {}",
            h(row),
            pd_side(left)
        ),
        P::GiveNectar => "give 1 nectar to another player; then lay 2 eggs on this bird or gain 2 dice from the birdfeeder".into(),
        P::ReplaceForest => "you may play this bird over a bird in your forest, paying no egg cost; then lay 4 eggs on it and gain 2 fruit from the supply".into(),
        P::PlayDiscount(x) => format!("play another bird in your {}, paying 1 egg less", h(x)),
        P::PlayAtGameEnd { disc } => {
            if disc == 0 {
                "play a bird from your hand".into()
            } else {
                format!("play a bird from your hand, paying {} less", pd_eggs(disc))
            }
        }
        P::EggsThenPlay => "discard 2 eggs from your forest; if you do, play a bird in your grassland, ignoring its egg cost".into(),
        P::CacheFromSupply { mask, max } => {
            format!("cache up to {max} {} from your supply on this bird", pd_mask(mask))
        }
        P::MagpieRowColumn => "discard 1 egg from each other bird in this row and column; cache 2 seed from the supply here per egg discarded".into(),
        P::BonusSwap4Keep2 => "discard 1 bonus card, then draw 4 bonus cards and keep 2".into(),
        P::BonusPerBirdKeep1 { h: x } => format!("draw 1 bonus card per bird in your {}; keep 1", h(x)),
        P::BonusKea => "draw 1 bonus card; you may discard any number of food for 1 more bonus card each; keep 1".into(),
        P::BonusDraw3Discard2 => "draw 3 bonus cards, then discard 2 bonus cards".into(),
        P::BonusFromDiscard => "take 1 card from the bonus card discard pile".into(),
        P::BonusDraw4Keep1 => "draw 4 bonus cards and keep 1".into(),
        P::PinkLaySmall { below } => {
            format!("{lay_action}lay 1 egg on a bird with a wingspan under {below} cm")
        }
        P::PinkLayThis => format!("{lay_action}lay 1 egg on this bird"),
        P::PinkNectar => "when another player gains nectar, gain 1 nectar from the supply".into(),
        P::PinkFoodActionEotPred { mask } => pred(format!(
            "when another player takes the gain food action, gain {} from the birdfeeder at the end of their turn",
            pd_die(mask)
        )),

        // ---- Asia -----------------------------------------------------------
        P::GainSupplyOf { mask } => format!("gain {} from the supply", pd_one(mask)),
        P::TuckUpTo { max, then } => format!(
            "tuck up to {} from hand behind this bird{}",
            pd_cards(max),
            match then {
                Some(b) => format!("; if you tucked any, {}", pd_tuck_benefit(b)),
                None => String::new(),
            }
        ),
        P::TrayDiscardLay { predator } => format!(
            "discard any number of tray cards and refill the tray; if one discarded is {}, lay 1 egg on this bird",
            if predator { "a predator" } else { "a grassland bird" }
        ),
        P::MoveToNeighbor { left } => format!(
            "if no bird is to the right of this one, move it to the mat of the player to your {}; if you do, draw 3 cards",
            pd_side(left)
        ),
        P::PushLuck { dice, mask } => pred(format!(
            "choose {} and roll up to 3 times: each roll showing {} caches 1 of it here; a roll showing none ends it and loses what it cached",
            pd_n(dice, "die", "dice"),
            pd_or(mask)
        )),
        P::RollAnyCache { dice, food: x, all_card } => format!(
            "roll any {}: if one shows {1}, cache 1 {1} here{2}",
            pd_n(dice, "die", "dice"),
            f(x),
            if all_card { format!("; then each player may discard 1 card to gain 1 {}", f(x)) } else { String::new() }
        ),
        P::MoveFishRoll => "you may move 1 fish cached here to your supply; then roll any 2 dice: if one shows fish, cache 1 fish here".into(),
        P::RollPerBird { h: x } => format!(
            "roll 1 die once per bird in your {}: if fish shows, gain 1 fish, which you may cache here",
            h(x)
        ),
        P::RollGainShown { h: x } => format!(
            "roll 1 die per bird with an egg in your {}; gain 1 food of a type rolled",
            h(x)
        ),
        P::AllRollGain => "each player may roll any 1 die and gain that food".into(),
        P::DrawWingspanLuck => pred("up to 3 times, draw a card from the deck: if their wingspans stay under 110 cm in total, tuck them here; otherwise discard them".into()),
        P::DrawPerEggKeep1 { h: Some(x) } => {
            format!("draw 1 card per bird with an egg in your {}; keep 1", h(x))
        }
        P::DrawPerEggKeep1 { h: None } => "draw 1 card per bird with an egg in this column; keep 1".into(),
        P::CacheFromFeeder { mask } => format!("cache {} from the birdfeeder on this bird", pd_die(mask)),
        P::DiscardForLay1 { food: x } => format!("discard 1 {}; if you do, lay 1 egg on this bird", f(x)),
        P::CardForLay => "discard 1 card from hand; if you do, lay 1 egg on this bird".into(),
        P::EggForFood { food: x } => {
            format!("discard 1 egg from any of your birds; if you do, gain 1 {} from the supply", f(x))
        }
        P::TuckIfLaidHere => "if you laid an egg on this bird this turn, tuck 1 card from the deck behind it".into(),
        P::AllTuckCache { h: x, food: y } => format!(
            "all players may tuck 1 card from hand behind a bird in their {0} and/or cache 1 {1} from their supply on a bird in their {0}",
            h(x),
            f(y)
        ),
        P::AllCacheFromSupply { h: x, food: y } => format!(
            "all players may cache 1 {} from their supply on a bird in their {}",
            f(y),
            h(x)
        ),
        P::TrayTuckCost { mask } => {
            format!("tuck a tray card whose food cost shows {} behind this bird", pd_or(mask))
        }
        P::AllLayN { all, extra } => {
            if extra == 0 {
                format!("all players lay {}", pd_eggs(all))
            } else {
                format!("all players lay {}; you lay {extra} more", pd_eggs(all))
            }
        }
        P::AllGainLay { food: x } => format!("all players gain 1 {} from the supply; you also lay 1 egg", f(x)),
        P::CacheThenMayTuck => "cache 1 food from your supply on any of your birds; if you do, you may tuck 1 card from hand behind this bird".into(),
        P::DrawOthersKeepIf { test } => format!(
            "draw 1 card from the deck; every other player draws 1 card from the deck and keeps it only if {}",
            pd_test(test)
        ),
        P::GiveCardThen { lay } => format!(
            "give 1 card from hand to another player; if you do, {}",
            if lay { "lay 2 eggs on this bird" } else { "draw 2 cards" }
        ),
        P::LayIfFewEggs { n } => format!("if your birds hold fewer than {} in total, lay 1 egg on this bird", pd_eggs(n)),
        P::LayIfHas { food: x } => format!("if you have {} in your supply, lay 1 egg on this bird", f(x)),
        P::CacheOrTuckThenTuck => "cache 1 food from your supply here or tuck 1 card from hand here; if you do, tuck 1 card from the deck behind this bird".into(),
        P::AllEggForCard => "each player may discard 1 egg to draw 1 card from the deck".into(),
        P::SeedOrDeckTuck => "gain 1 seed from the supply or tuck 1 card from the deck behind this bird".into(),
        P::GainIfFeederGained { had, get } => format!(
            "if you gain {} from the birdfeeder this turn, gain 1 {} from the supply (once per turn)",
            f(had),
            f(get)
        ),
        P::DrawTraySlot { k } => match k {
            0 => "take the leftmost card in the tray".into(),
            1 => "take the middle card in the tray".into(),
            2 => "take the rightmost card in the tray".into(),
            _ => format!("take the card in tray slot {}", k + 1),
        },
        P::AllDiscardForLay { food: x } => {
            format!("all players may discard 1 {} from their supply to lay 1 egg", f(x))
        }
        P::LayInColumn => "lay 1 egg on another bird in this column".into(),
        P::PinkLayOver { nests, below, over } => {
            let mut s = format!("{lay_action}lay 1 egg on another bird");
            if nests != 0 {
                s += &format!(" with a {} nest", pd_nests(nests));
            }
            if below != 0 {
                s += &format!(" with a wingspan under {below} cm");
            }
            if over > 0 {
                s += &format!(", even up to {over} over its egg limit");
            }
            s
        }
        P::TealLayPerColumnEggs => "lay 1 egg on this bird per other bird with an egg in this column".into(),
        P::TealLayNeighbors => "lay 1 egg on each bird directly left and right of this one".into(),
        P::TealAllActionsBundle => "if you took all 4 types of action this round, gain 1 food of any type, lay 1 egg and draw 1 card from the deck".into(),
        P::TealDrawTuck { draw, tuck, must } => format!(
            "draw {} from the deck, then tuck {}{} from hand behind this bird",
            pd_cards(draw),
            if must { "" } else { "up to " },
            pd_cards(tuck)
        ),
        P::TealDrawPer3Eggs { h: x } => format!(
            "draw 1 card from the deck per 3 eggs in your {}; then tuck up to 2 cards behind this bird",
            h(x)
        ),
        P::TealGainPer3Eggs { h: x, mask } => format!(
            "gain {} per 3 eggs in your {}; you may cache up to 2 of them here",
            pd_one(mask),
            h(x)
        ),
        P::TealLayPerLeft => "lay 1 egg on this bird per bird to its left in this row".into(),
        P::TealGainIfAllActions { n } => {
            format!("if you took all 4 types of action this round, gain {}", pd_wild(n))
        }
        P::TealCacheEach { row } => format!(
            "cache 1 food from your supply on each {}",
            if row { "other bird in this row" } else { "of your other birds" }
        ),
        P::TealDraw5 { give } => format!(
            "draw 5 cards from the deck; keep 1, tuck 1 behind this bird{}, and discard the rest",
            if give { ", give 1 to another player" } else { "" }
        ),
        P::TealPredators => "activate the brown powers of your other predator birds".into(),
        P::TealRodentRoll => "roll all 5 dice and reroll any of them up to twice; with 3 or more rodents, draw 2 bonus cards and keep 1; then reset the birdfeeder".into(),
        P::LayColumnEach { n } => format!("lay {} on each other bird in this column", pd_eggs(n)),
        P::BonusDraw2OthersPay => "draw 2 bonus cards and keep 1; each other player may discard 2 resources to do the same".into(),
        P::LayPerOtherIn { h: x } => format!("lay 1 egg on this bird per other bird in your {}", h(x)),
        P::StealNeighbors { food: x } => format!(
            "steal 1 {} from each neighbour's supply; each of them may gain 1 food of any type from the supply",
            f(x)
        ),
        P::ScoreBonusNow { swap } => format!(
            "score 1 of your bonus cards now, caching 1 food from the supply here per point{}",
            if swap { "; then discard that bonus card and draw a new one" } else { "" }
        ),
        P::AllDrawGainPlus { food: x } => format!(
            "all players draw 1 card from the deck and gain 1 {} from the supply; you draw 1 more card from the deck",
            f(x)
        ),
        P::AllDraw2Plus1 => "all players draw 2 cards from the deck; you draw 1 more".into(),
        P::CopyWhite => "copy the 'when played' power of a bird on a neighbour's mat".into(),
        P::PlayIgnore { h: x, food: y } => format!(
            "play another bird in your {}, ignoring 1 egg or 1 {} of its cost",
            h(x),
            f(y)
        ),
        P::Draw4Tuck2 => "draw 4 cards; tuck 2 behind this bird and keep 2".into(),
        P::BonusDrawNKeep1 { n } => format!("draw {n} bonus cards and keep 1"),
        P::LayNestGroup => "lay 1 egg on each bird of a connected group of your birds sharing a nest type".into(),
        P::CopyBonus { left } => format!("copy a bonus card of the player to your {}", pd_side(left)),

        // ---- Americas -------------------------------------------------------
        P::AttractHum { other_row } => format!(
            "attract 1 hummingbird{}",
            if other_row { " to a row other than this bird's" } else { "" }
        ),
        P::TuckForHum { attract } => format!(
            "tuck 1 card from hand behind this bird to {} 1 hummingbird",
            if attract { "attract" } else { "return" }
        ),
        P::TuckReturnRow => "tuck 1 card from hand behind this bird to return the hummingbird in this row".into(),
        P::ReturnIfIn { h: x } => format!("if there is a hummingbird in your {}, return it", h(x)),
        P::HumGroups { groups } => {
            let names: Vec<&str> = [(BEE, "bee"), (BRILLIANT, "brilliant"), (EMERALD, "emerald"), (MANGO, "mango"), (TOPAZ, "topaz")]
                .iter()
                .filter(|&&(b, _)| groups & b != 0)
                .map(|&(_, n)| n)
                .collect();
            format!("attract or return 1 hummingbird of the {} group", names.join("/"))
        }
        P::AllHum { kind } => format!(
            "all players may {} 1 hummingbird, starting with the player of your choice",
            match kind {
                HumKind::Attract => "attract",
                HumKind::Return => "return",
                HumKind::Any => "attract or return",
            }
        ),
        P::DiscardForHum { food: x } => format!("discard 1 {} to attract or return 1 hummingbird", f(x)),
        P::HumDownTuck2 => "move 1 hummingbird token down 1 space to tuck 2 cards from the deck behind this bird".into(),
        P::BatFalcon => pred("look at 2 cards of the hummingbird deck: if either is of a group on your mat, tuck 1 here; discard the rest".into()),
        P::TealHum { attract } => format!("{} up to 2 hummingbirds", if attract { "attract" } else { "return" }),
        P::BonusPerHum => "draw 1 bonus card per hummingbird on your mat; keep 1".into(),
        P::BonusPerNest { nest } => {
            format!("draw 1 bonus card per bird you have with a {} nest; keep 1", pd_nest(nest))
        }
        P::BonusDraft => "draw as many bonus cards as players + 1; starting with you, each player keeps 1, and you keep the last".into(),
        P::ResetCacheAll { mask } => {
            format!("reset the birdfeeder; cache every {} die from it on this bird", pd_mask(mask))
        }
        P::ResetCacheAllGain { mask } => format!(
            "reset the birdfeeder; cache {} from it here; if you do, all players gain 1 of that food from the supply",
            pd_one(mask)
        ),
        P::CacheSupplyPred { food: x } => pred(format!("cache 1 {} from the supply on this bird", f(x))),
        P::Seriema => "discard 1 seed to reset the birdfeeder; then gain every seed die and cache every rodent die from it here".into(),
        P::PotooGain => "you may reset the birdfeeder; gain 1 invertebrate die from it".into(),
        P::LayIfAdjacentNest { nest } => format!(
            "if 1 adjacent bird has a {} nest, lay 1 egg on this bird; if 3 do, lay 2",
            pd_nest(nest)
        ),
        P::LayOnEmpty => "lay 1 egg on one of your birds with no eggs".into(),
        P::CardForLayAny => "discard 1 card from hand to lay 1 egg on any of your birds".into(),
        P::CachedForLay2 => "discard 1 cached food from any of your birds to lay 2 eggs on this bird".into(),
        P::MoveEggs => "move up to 3 eggs from your other birds to this bird, or from this bird to your other birds".into(),
        P::Seedeater => "discard 1 seed to lay 1 egg on each bird directly left and right of this one; you may discard 1 more seed to lay 1 egg on this bird".into(),
        P::LayEachIf(cond) => format!(
            "lay 1 egg on each of your birds {}",
            match cond {
                EachCond::CostHas(m) => format!("whose food cost shows {}", pd_or(m)),
                EachCond::CostWild => "whose food cost shows the wild food".into(),
                EachCond::NotBrown => "without a brown power".into(),
                EachCond::LimitAtLeast(n) => format!("with an egg limit of {n} or more"),
            }
        ),
        P::DeckSort { mask, tuck_match } => {
            let tuck = "tuck it behind this bird";
            let disc_match = "discard it and gain 1 of that food";
            let disc_other = format!("discard it and gain {}", pd_one(mask));
            if tuck_match {
                format!("draw 1 card from the deck: if its cost shows {}, {tuck}; otherwise {disc_other}", pd_or(mask))
            } else {
                format!("draw 1 card from the deck: if its cost shows {}, {disc_match}; otherwise {tuck}", pd_or(mask))
            }
        }
        P::CardsForCards { max } => format!("discard up to {} from hand, then draw that many", pd_cards(max)),
        P::EggDraw => "discard 1 egg to draw 1 card; you may discard 1 more egg to draw 2 more cards".into(),
        P::TrayLargest => "take the tray card with the largest wingspan".into(),
        P::Jacana => "refill the tray; if you do, you may swap 1 card from hand for 1 tray card".into(),
        P::NeighborCards { left } => format!(
            "if the player to your {} has at least 2 cards in hand, draw 1 card",
            pd_side(left)
        ),
        P::Limpkin => pred("discard 1 card with invertebrate in its cost from the tray or your hand; if you do, cache 1 invertebrate here".into()),
        P::TuckSmallCache { below } => pred(format!(
            "tuck 1 bird from hand with a wingspan under {below} cm behind this bird; if you do, cache 1 invertebrate or rodent from the supply here"
        )),
        P::Grackle => "tuck 1 card from the deck, or up to 3 cards from hand, behind this bird".into(),
        P::IbisTuckDraw => "you may reset the tray; tuck 1 card from hand behind this bird to draw 1 card".into(),
        P::Screamer => "tuck 1 card from hand behind this bird, or discard 1 card tucked here to draw 3 cards".into(),
        P::FoodDraw2Tuck { food: x } => format!(
            "discard 1 {} to draw 2 cards; you may tuck either or both behind this bird",
            f(x)
        ),
        P::Curassow => "gain 1 food of any type from the supply; every player with less of that food than you gains 1".into(),
        P::Oilbird => "choose a food type; every player without any may gain 1 of it from the supply".into(),
        P::GainNotInFeeder => "gain 1 food (not nectar) of a type not shown in the birdfeeder".into(),
        P::GainOthersHave => "gain 1 food of a type another player has in their supply".into(),
        P::GiveForTwo { food: x } => format!("give 1 {0} to another player to gain 2 {0} from the supply", f(x)),
        P::AllEggForCoreFood { h: x } => format!(
            "all players may discard 1 egg from a bird in their {} to gain 1 food (not nectar) from the supply",
            h(x)
        ),
        P::CopyAny { row } => format!("copy the brown power of a bird in another player's {}", h(row)),
        P::MoveWithCube => "if this bird is the rightmost in its habitat, move it with your action cube to another habitat and continue your turn there".into(),
        P::ActivateRowAny => "activate any or all brown powers in this row".into(),
        P::PlayInColumn => "play another bird in this column".into(),
        P::Hornero => "put a placeholder egg on the first empty space of each habitat; it pays 1 egg for the next bird played there".into(),
        P::Warbler => "each other player draws 2 cards, keeps 1 and gives you 1; you draw 2 more and keep 2 of these cards".into(),
        P::TealCacheOnCost { food: x } => format!(
            "cache 1 {0} from the supply on each of up to 3 of your birds with {0} in their cost",
            f(x)
        ),
        P::TealLayPerBird { h: x } => format!("lay 1 egg on this bird per bird in your {}", h(x)),
        P::TealGainPerEmpty { food: x } => format!(
            "gain 1 {} per empty space in your forest; you may cache any of them here",
            f(x)
        ),
        P::TealEggOrCardPerEmpty => "per empty space in your forest, lay 1 egg on this bird or draw 1 card from the deck".into(),
        P::TealTuckAdjacent => "tuck 1 card from hand behind any birds adjacent to this one; draw 1 card from the deck for each".into(),
        P::TealAllDraw4 => "all players draw 4 cards from the deck, keep 1 and discard the rest; you may tuck 1 behind this bird instead of discarding it".into(),
        P::TealDraw2Tuck => "draw 2 cards from the deck; you may tuck either or both behind this bird".into(),
        P::PinkTuckEotDraw => "when another player tucks a card on their turn, draw 1 card from the deck at the end of their turn".into(),
        P::PinkResetGain { food: x } => format!(
            "when another player resets the birdfeeder, gain 1 {0} from it if it shows {0}",
            f(x)
        ),
        P::PinkResetCache { mask } => format!(
            "when another player resets the birdfeeder, cache {} from it on this bird",
            pd_die(mask)
        ),
        P::PinkResetLay => "when another player resets the birdfeeder, lay 1 egg on this bird".into(),
        P::PinkLayTuck => format!("{lay_action}tuck 1 card from hand behind this bird"),
        P::PinkNoBrownEot => "when another player plays a bird without a brown power, draw 1 card at the end of their turn".into(),
        P::PinkDrawBoth => "when another player takes the draw cards action, you both draw 1 card from the deck".into(),
        P::PinkLayAllGain { food: x } => format!(
            "{lay_action}all players gain 1 {} from the supply, and you gain 1 more",
            f(x)
        ),
        P::PinkLayRow => format!("{lay_action}lay 1 egg on another bird in this row"),

        // ---- Promos ---------------------------------------------------------
        P::AllTuckIn { h: x } => format!(
            "all players may tuck 1 card from hand behind a bird in their {}; if you do, tuck 1 card from the deck behind this bird",
            h(x)
        ),
        P::DrawReveal { then } => format!(
            "reveal the top card of the deck: {}",
            match then {
                RevealThen::GainCacheInv => "if its cost shows invertebrate, gain 1 invertebrate and cache 1 invertebrate here; then discard it",
                RevealThen::GainInv => "if its cost shows invertebrate, gain 1 invertebrate; then discard it",
                RevealThen::Fernbird => "if its cost shows invertebrate, keep it or discard it to lay 1 egg on this bird; else discard it",
                RevealThen::Beak => "lay 2 eggs on this bird if its beak points left, else 1; then discard it",
                RevealThen::Copy => "if it has a brown power, you may copy it; then discard it",
            }
        ),
        P::Stitchbird => "discard 1 food of any type to reveal the top card of the deck: lay 2 eggs on this bird if its beak points left, else 1".into(),
        P::RollOpposite => "roll any 1 die; gain its food or the food on its opposite face".into(),
        P::TrayCopy => "you may reset or refill the tray; discard a tray bird with a brown power, and you may copy that power".into(),
        P::CardNestLay2 => "discard 1 card from hand; lay 2 eggs on one of your birds with the same nest type".into(),
        P::LayThisOthersNest { n, nest } => format!(
            "lay {} on this bird; every other player lays 1 egg on a bird with a {} nest",
            pd_eggs(n),
            pd_nest(nest)
        ),
        P::AdjBrown => "activate the brown power of a bird adjacent to this one".into(),
        P::PrairieFalcon => pred("tuck a tray bird with a wingspan under 65 cm behind this bird, or cache 1 rodent from the birdfeeder here".into()),
        P::DrawThenTuck => "draw 1 card from the deck, then tuck 1 card from hand behind this bird".into(),
        P::Tanager => "you may reset the birdfeeder; gain 1 invertebrate and/or 1 fruit from it; if you do, each other player may gain 1 invertebrate or fruit from it".into(),
        P::Surfbird => "all players draw 1 card from the deck; you may swap 1 card from hand for 1 tray card".into(),
        P::ScreechOwl => pred("roll all birdfeeder dice; cache 1 invertebrate and/or 1 rodent shown here; then reset the birdfeeder".into()),
        P::CanadaJay => "cache 1 food from your supply here and/or gain 1 food of a type cached here".into(),
        P::AllLayOrDraw => "choose: all players lay 1 egg, or all players draw 1 card from the deck".into(),
        P::PenguinOf { food: x } => pred(format!(
            "draw 5 cards from the deck and discard them; cache 1 {0} here per {0} in their food costs",
            f(x)
        )),
        P::DeckLook { mode } => match mode {
            LookMode::Scaup => "draw 3 cards from the deck; keep 1 or tuck 1 behind this bird, and put the other 2 back on top of the deck".into(),
            LookMode::Gyrfalcon => pred("look at the top 3 cards of the deck; tuck 1 with a wingspan under 100 cm here, and put the rest back on top".into()),
            LookMode::Dabchick => "draw 3 cards from the deck; keep 1, put 1 back on top of the deck and discard 1".into(),
            LookMode::Crane => "draw 2 cards from the deck; keep 1 and put the other back on top of the deck".into(),
        },
        P::FoodTrayTuck2 { mask } => {
            format!("discard {} to tuck up to 2 tray cards behind this bird", pd_one(mask))
        }
        P::IvoryGull => "choose a food in the cost of the top card of the discard pile and cache 1 of it here; food cached here may pay for bird powers".into(),
        P::GainDieIf { cond } => match cond {
            DieCond::FewerFood(n) => {
                format!("if you have fewer than {n} food in your supply, gain 1 die from the birdfeeder")
            }
            DieCond::MoreThanNeighbors => {
                "if you have more food than each neighbour, gain 1 die from the birdfeeder".into()
            }
        },
        P::Pintail => "tuck 1 card from hand behind this bird to draw 1 card from the deck; you may swap it for the next card up to twice".into(),
        P::RollOutsideGainCache { food: x } => pred(format!(
            "roll all dice not in the birdfeeder: if any shows {0}, gain 1 {0} and cache 1 {0} here",
            f(x)
        )),
        P::PipingPlover => pred("roll any 1 die up to 3 times; when it shows invertebrate, cache 1 invertebrate here".into()),
        P::Ptarmigan => "cache 1 seed or fruit die from the birdfeeder here; food cached here may pay for birds as any food but nectar".into(),
        P::TrayCostTake { mask } => format!(
            "you may reset or refill the tray; take a tray card whose cost shows {}",
            pd_or(mask)
        ),
        P::GiveFoodThen { mask, then } => format!(
            "give {} to another player; then {}",
            pd_one(mask),
            match then {
                GiveThen::TuckLay => "tuck 1 card from the deck behind this bird and lay 1 egg on it",
                GiveThen::Lay2 => "lay 2 eggs on this bird",
            }
        ),
        P::TuckColumn => "tuck 1 card from hand behind each of 1-3 birds in this column; if you tucked any, draw 1 card".into(),
        P::ResetLayIfNo { food: x } => {
            format!("reset the birdfeeder; if no die shows {}, lay 1 egg on this bird", f(x))
        }
        P::Shelduck => "if an adjacent bird has an egg, draw 1 card; otherwise lay 1 egg on this bird".into(),
        P::GainIfFeederLacks { lack, gain } => format!(
            "if no birdfeeder die shows {}, gain 1 {} from the supply",
            f(lack),
            f(gain)
        ),
        P::CacheFor { mask, then } => format!(
            "cache {} from your supply on this bird; if you do, {}",
            pd_one(mask),
            match then {
                CacheThen::LayThis => "lay 1 egg on this bird".to_string(),
                CacheThen::LayIn(x) => format!("lay 1 egg on a bird in your {}", h(x)),
                CacheThen::Draw => "draw 1 card".to_string(),
            }
        ),
        P::MayResetGain { mask } => {
            format!("you may reset the birdfeeder; gain {} from it", pd_die(mask))
        }
        P::TopDiscardGain { food: x } => format!(
            "if the top card of the discard pile shows {0} in its cost, gain 1 {0} from the supply",
            f(x)
        ),
        P::EggToAdjDraw => "move 1 egg from this bird to an adjacent bird to draw 1 card".into(),
        P::OtherHasGain { food: x } => pred(format!(
            "if another player has {0} in their supply, gain 1 {0} from the supply",
            f(x)
        )),
        P::PairGain => "if 2 birdfeeder dice show the same face, gain 1 of them".into(),
        P::DiscardAllTuck3 => "discard all the food in your supply (at least 1) to tuck 3 cards from the deck behind this bird".into(),
        P::LayIfEggs23 => "if this bird holds 2 or 3 eggs, lay 1 egg on it".into(),
        P::GainOthersEggFor { food: x } => format!(
            "gain 1 {0} from the supply; every other player may discard 1 egg to gain 1 {0}",
            f(x)
        ),
        P::GainNotShown => "gain 1 food of a type not shown in the birdfeeder".into(),
        P::Nightjar => pred("draw cards from the deck until one is not a forest bird; cache 1 invertebrate here per forest bird drawn; discard them all".into()),
        P::TuckCopy => "tuck a bird with a brown power from hand behind this bird; you may copy its power".into(),
        P::TrayTuckTotal { below } => pred(format!(
            "you may refill the tray; tuck tray cards with a total wingspan under {below} cm behind this bird"
        )),
        P::PointsLuck => "up to 3 times, draw a card from the deck: if their points stay under 6 in total, tuck them here; otherwise discard them".into(),
        P::ResetEachGain => "reset the birdfeeder; starting with you, each player gains 1 die from it".into(),
        P::ResourceFor2Dice => "discard 1 food, egg or card to gain 2 dice from the birdfeeder; cache 1 of them here".into(),
        P::RosyFinch => "draw 2 bonus cards; keep 1 and score the other now, laying 1 egg on this bird per point".into(),
        P::Florican => "draw 3 bonus cards and score 1 of them now, caching 1 seed here per point; discard all 3".into(),
        P::PlayPlus { h: hab, then } => format!(
            "play another bird in {}; then {}",
            match hab {
                Some(x) => format!("your {}", h(x)),
                None => "this bird's habitat".to_string(),
            },
            match then {
                PlusThen::Brown => "you may activate its brown power",
                PlusThen::Bonus => "draw 1 bonus card",
                PlusThen::LayBoth => "lay 1 egg on each of the two birds",
                PlusThen::CacheSpent => "cache here the food you paid for it",
            }
        ),
        P::PlayFromTray => "play a bird from the tray".into(),
        P::WhipPoorWill => "draw 2 bonus cards and keep 1, or discard 2 food of any type to keep both".into(),
        P::PrairieChicken => "draw 2 bonus cards; keep 1, and the other is scored by every player at game end".into(),
        P::Pyrrhuloxia => "reset the birdfeeder and gain every seed die in it; tuck 1 card from the deck behind this bird per die left".into(),
        P::VirginiaRail => "discard any number of cards from hand; draw that many plus 1".into(),
        P::AllBonusPlus1 => "all players draw 1 bonus card; you draw 1 more".into(),
        P::TuckForBonus => "tuck up to 5 cards from hand behind this bird; draw that many bonus cards and keep 1".into(),
        P::BonusDraftN => "draw as many bonus cards as players; starting with you, each player keeps 1".into(),
        P::BonusSwapPlus1 => "discard any number of bonus cards; draw that many plus 1".into(),
        P::AllLayEachNest { nest } => {
            format!("all players lay 1 egg on each of their birds with a {} nest", pd_nest(nest))
        }
        P::TuckDeckPer { per } => format!(
            "tuck 1 card from the deck behind this bird per {}",
            match per {
                PerCount::StarNests => "bird you have with a star nest, this one included",
                PerCount::OthersInRow => "other bird in this habitat",
                PerCount::RowColumnOthers => "other bird in this row and column",
                PerCount::Flocking => "bird you have with a flocking power, this one included",
            }
        ),
        P::BonusKeepGive => "draw 2 bonus cards; keep 1 and give the other to another player".into(),
        P::BonusPass => "draw 2 bonus cards; starting with you, each player passes 1 bonus card to the left; then discard 1".into(),
        P::BonusGiveDraw2 => "give 1 bonus card to another player; if you do, draw 2 bonus cards and lay 1 egg on this bird".into(),
        P::BonusForFish => "discard up to 3 bonus cards, caching 3 fish here for each; then draw 1 bonus card".into(),
        P::BonusCycle => "draw 1 bonus card; up to twice, discard 1 bonus card to draw another".into(),
        P::ShorePlover => "draw 2 bonus cards; you may discard rodents for 2 more each; keep 1".into(),
        P::Takahe => "draw 2 bonus cards; if this habitat holds more than 1 bird, discard 1 bonus card".into(),
        P::DiscardDraft => "shuffle the discard pile and draw players + 1 cards from it; starting with you, each player keeps 1, and you keep the last".into(),
        P::AlpineSwift => "move your action cube to this habitat and take its action".into(),
        P::Siskin => "each other player may give you 1 food of any type to lay 2 eggs; if you received fewer than 3, tuck 2 cards from the deck behind this bird".into(),
        P::NeighborTypes { left } => format!(
            "for each food type in the supply of the player to your {}, gain 1 of it from the supply",
            pd_side(left)
        ),
        P::BonusSwap4Draw => "you may discard 1 bonus card to draw 4 bonus cards and keep 1; then draw 1 card".into(),
        P::BonusRedraw => "draw 1 bonus card; up to 3 times, discard the last one drawn to draw another".into(),
        P::Jackdaw => "cache this round's goal tile here (worth 1 point; the round scores no goal)".into(),
        P::FishOwl => "draw 1 bonus card; you may discard 1 bonus card to cache 3 fish here".into(),
        P::ParadiseFlycatcher => "all players gain 1 food of any type, lay 1 egg and draw 1 card from the deck; then you do it once more".into(),
        P::BonusFromDiscard3 => "draw 3 cards from the bonus card discard pile; keep 1".into(),
        P::ResetDrawSeed => "reset the birdfeeder; draw 1 card per seed die shown; you may tuck any of them behind this bird".into(),
        P::MountainQuail => "reset the birdfeeder; remove every die showing a face you choose; lay 1 egg on this bird per die removed".into(),
        P::MoveEggs4 => "move up to 4 eggs between your birds".into(),
        P::Grosbeak => "if fewer than 2 seed are cached here, cache 2 seed from the supply; seed cached here may be spent as if in your supply".into(),
        P::Puffin => pred("roll all dice not in the birdfeeder 3 times; cache every fish rolled here".into()),
        P::CacheForDice => "cache up to 3 food from your supply here; gain 1 die from the birdfeeder for each".into(),
        P::TealCubesTuckDeck { h: x } => format!(
            "choose another player; per action cube on their {}, tuck 1 card from the deck behind this bird",
            h(x)
        ),
        P::Kiwi => "cache 2 invertebrate from the supply here; invertebrate cached here may be spent while this bird holds an egg".into(),
        P::PheasantLay => "if you have a bird with 2 or more eggs in each habitat, lay 3 eggs on this bird".into(),
        P::Snipe => "draw 1 card per action type you used this round; keep 1 or tuck 1 behind this bird".into(),
        P::CurlewLay => "if this habitat has a predator, lay 2 eggs on this bird".into(),
        P::ColumnLay => "in each full column, lay 1 egg on a bird".into(),
        P::TuckHandCount { food: x } => pred(format!(
            "tuck 1 card from hand behind this bird; gain 1 {0} per {0} in its cost",
            f(x)
        )),
        P::LayRowColumn => "lay 1 egg on each bird in this row and column".into(),
        P::ActivatePredators => "activate the brown power of each of your predators; cache 1 food of any type here per success".into(),
        P::CachePerForestCost => "cache 1 invertebrate or fruit here per forest bird with invertebrate or fruit in its cost".into(),
        P::Dovekie => "choose a player; draw 1 card per bird of theirs with a game-end power; play 1 of them for free".into(),
        P::CopyYellow => "copy a game-end power of one of your birds or a neighbour's bird".into(),
        P::Wagtail => "counts double for your bonus cards".into(),
        P::PenguinPlay => "draw 5 cards; play 1 of them for free; if its cost shows fish, cache 2 fish here".into(),
        P::ResetCacheTwice { mask } => format!(
            "twice: reset the birdfeeder and cache every {} die from it on this bird",
            pd_mask(mask)
        ),
        P::CrestedTit => "if your supply holds exactly 5 food types, cache 4 food of any type here".into(),
        P::LayAdjNest { nest, n } => format!(
            "lay {} on each adjacent bird with a {} nest",
            pd_eggs(n),
            pd_nest(nest)
        ),
        P::BonusPerOtherBonusBirds => "choose another player; draw 1 bonus card per bird of theirs with a bonus-card power; keep 1".into(),
        P::PinkCache { from_supply, die } => {
            let base = if from_supply {
                "when another player caches food, cache 1 food from the supply on this bird"
            } else {
                "when another player caches food, cache 1 food from your supply on this bird"
            };
            if die {
                format!("{base}, then gain 1 die from the birdfeeder at the end of their turn")
            } else {
                base.into()
            }
        }
        P::PinkUpgrade => "when another player pays to upgrade an action, get the same: cache that food here, lay 1 egg here, or tuck that card here".into(),
        P::PinkResetEot { cache } => format!(
            "when another player resets the birdfeeder, {} 1 die from it at the end of their turn",
            if cache { "cache here" } else { "gain" }
        ),
        P::PinkPlayed { cond } => match cond {
            PlayedCond::StarNest => "when another player plays a bird with a star nest, lay 1 egg on one of your star-nest birds".into(),
            PlayedCond::Cost3 => "when another player plays a bird with a food cost of 3, draw 1 card".into(),
            PlayedCond::White => "when another player plays a bird with a 'when played' power, gain 1 die from the birdfeeder".into(),
        },
        P::PinkPlayLay { h: x } => format!("when another player plays a bird in their {}, lay 1 egg on this bird", h(x)),
        P::PinkGain { food: x } => format!("when another player gains {0}, gain 1 {0} from the supply", f(x)),
        P::PinkBonus => "when another player draws a bonus card, draw 1 bonus card and discard 1 at the end of their turn".into(),
        P::PinkDrawEot { tray } => format!(
            "when another player takes the draw cards action, draw 1 card from the {} at the end of their turn",
            if tray { "tray" } else { "deck" }
        ),
        P::PinkFlockTuck => "when another player tucks a card behind a flocking bird, tuck 1 card from the deck behind this bird".into(),

        #[allow(unreachable_patterns)]
        _ => return None,
    };
    Some(s)
}

/// What a bonus card counts and pays, in our own words (from the engine's
/// `BonusCount` / `BonusVp`, not the printed card).
pub fn bonus_text(b: BonusId) -> (String, String) {
    use crate::data::{BonusCount as C, BonusVp as V};
    let Some(d) = BONUS_CARDS.get(b.0 as usize) else { return ("?".into(), "?".into()) };
    let hab = habitat;
    let rg = |a: u8, b: u8| if b <= a + 1 { format!("{a}") } else { format!("{a}–{}", b - 1) };
    let what = match d.count {
        C::Flag(_) => "Your birds that qualify for this card (the qualifying birds are marked in the card data)".into(),
        C::EggsAtLeast(n) => format!("Your birds holding at least {}", count(n as u32, "egg", "eggs")),
        C::FewestHabitat => "Birds in your habitat with the fewest birds".into(),
        C::InHand => "Bird cards in your hand at game end".into(),
        C::Tucked => "Your birds with at least 1 tucked card".into(),
        C::ColourColumns => "Columns whose 3 birds have 3 different power colours".into(),
        C::ColoursInOneRow => "Different power colours in your best single habitat".into(),
        C::WingspanRun(h) => format!("Longest run of neighbouring birds in your {} with steadily rising or falling wingspans (no-wingspan birds are wild)", hab(h)),
        C::NestSets => "Complete sets of the 4 nest types (a star nest can fill one gap per set)".into(),
        C::MatchingNestColumns => "Columns with matching nests: 2 matching score 1, 3 matching score 3".into(),
        C::FullNests => "Your birds holding as many eggs as their egg limit".into(),
        C::NestTypesIn(h) => format!("Different nest types among your {} birds (star nests are wild)", hab(h)),
        C::PointsRun(h) => format!("Longest run of neighbouring birds in your {} with strictly rising or falling printed points", hab(h)),
        C::CachedFood(_) => "Food of the card's types cached on your birds".into(),
        C::FoodInSupply => "Food tokens in your supply at game end".into(),
        C::TrackValue(g) => format!("Points your token is worth in hummingbird group {}", g + 1),
        C::TrackSpread => "Highest minus lowest point value among your hummingbird tokens".into(),
        C::TrackIcons => "Hummingbird spaces your tokens reached or passed".into(),
        C::TokensWorth(n) => format!("Hummingbird tokens worth at least {n} points"),
    };
    let pays = match d.vp {
        V::PerBird(v) => format!("{} each", count(v as u32, "point", "points")),
        V::Tiered(a, va, b, vb) => format!("{}: {va} pts · {b}+: {vb} pts", rg(a, b)),
        V::Tiered3(a, va, b, vb, c, vc) => {
            format!("{}: {va} pts · {}: {vb} pts · {c}+: {vc} pts", rg(a, b), rg(b, c))
        }
        V::AtMost(a, va, b, vb) => format!("≤{a}: {va} pts · ≤{b}: {vb} pts · more: 0"),
    };
    let pays = if matches!(d.count, C::MatchingNestColumns) { "as above".into() } else { pays };
    (what, if d.vp_provisional { format!("{pays} (provisional value)") } else { pays })
}

/// What a hummingbird gives when attracted (our wording, RULES-AMERICAS §AM-2.1).
pub fn hum_benefit_text(b: data::HumBenefit) -> &'static str {
    match b {
        data::HumBenefit::Card => "draw 1 card (tray or deck)",
        data::HumBenefit::Nectar => "gain 1 nectar",
        data::HumBenefit::Egg => "lay 1 egg on any of your birds",
        data::HumBenefit::Row => "by its row: forest 1 die from the feeder, grassland lay 1 egg, wetland draw 1 card",
        data::HumBenefit::Advance => "move any 1 of your tokens up the hummingbird track",
    }
}
