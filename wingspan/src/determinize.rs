//! Hidden information (DESIGN.md §3): what one seat can see, and resampling
//! everything else consistently with it.
//!
//! The true state knows every card. For an observer `o`:
//! - known to `o`: the tray, the discard pile, every bird on a mat, publicly
//!   known hand cards, publicly known tucked cards, the Oystercatcher pool,
//!   `o`'s own hand and bonus cards, and whatever `o` has privately seen
//!   (`Player::seen` / `bonus_seen`);
//! - hidden from `o`: the deck, other players' private hand cards, tucked
//!   cards `o` never saw, others' setup discards before the reveal; the bonus
//!   deck, others' bonus cards and others' held-aside bonus cards.
//!
//! `determinize` keeps every count (hand sizes, deck size, tucks per bird)
//! and every card `o` can see, and deals the hidden cards uniformly at random
//! back into the hidden positions.

use crate::cardset::{BonusSet, CardSet};
use crate::ids::*;
use crate::state::*;
use rand::seq::SliceRandom;
use rand::Rng;

/// Bird cards whose location `o` does not know.
pub fn hidden_birds(s: &GameState, o: Seat) -> CardSet {
    let me = s.player(o);
    // Cards put back on top of the deck are known to whoever put them there
    // (RULES-PROMOS §PR-2.2).
    let mut hidden = s.deck;
    for &c in s.deck_top.iter() {
        if c != NO_BIRD && me.seen.contains(CardId(c)) {
            hidden.remove(CardId(c));
        }
    }
    for q in s.seats().filter(|&q| q != o) {
        let pl = s.player(q);
        // A card `o` gave to `q` (Pink-Eared Duck, RULES-OCEANIA §OC-7.2) is in `o.seen`.
        hidden = hidden.union(&pl.hand.minus(&pl.hand_public).minus(&me.seen));
    }
    hidden = hidden.union(&s.tucked.minus(&s.tucked_public).minus(&me.seen));
    // Cards held aside or drawn for a choice (RULES-EUROPEAN §EU-3.5, §EU-7.8)
    // are private to their holder unless taken from the tray.
    if s.active != o {
        hidden = hidden.union(&s.aside.minus(&s.held_public));
    }
    if s.drawn_owner != o {
        hidden = hidden.union(&s.drawn.minus(&s.held_public));
    }
    // Cards given to a Yellow Warbler's owner: known to the owner and to
    // their givers (RULES-AMERICAS §AM-6.3).
    if s.gift_owner != o {
        hidden = hidden.union(&s.gift.minus(&me.seen));
    }
    hidden
}

pub fn hidden_bonus(s: &GameState, o: Seat) -> BonusSet {
    let mut hidden = s.bonus_deck.0;
    for q in s.seats().filter(|&q| q != o) {
        // Bonus cards `o` gave to another player stay known (§PR-3.4).
        hidden |= s.player(q).bonus.0 & !s.player(o).gave_bonus.0;
    }
    hidden |= s.bonus_limbo.0 & !s.player(o).bonus_seen.0;
    // Bonus cards taken from the public discard pile (Wrybill, §OC-7.6).
    BonusSet(hidden & !s.bonus_public.0)
}

#[derive(Clone, Copy)]
enum Pos {
    Deck,
    /// A known card on top of the deck, at this depth (§PR-2.2).
    DeckTop(usize),
    Hand(Seat),
    Tucked,
    Limbo,
    Aside,
    Drawn,
    Gift,
}

/// A state consistent with everything `o` can see, with all hidden cards
/// redealt at random.
/// Only `o`'s own plan is known to `o`.
fn own_plan_only(t: &mut GameState, o: Seat) {
    for q in 0..MAX_PLAYERS {
        if q != o.idx() {
            t.plan[q] = 0;
        }
    }
}

pub fn determinize<R: Rng>(s: &GameState, o: Seat, rng: &mut R) -> GameState {
    let mut t = *s;
    own_plan_only(&mut t, o);

    // ---- birds ---------------------------------------------------------
    let hidden = hidden_birds(s, o);
    let mut positions: Vec<(Pos, CardId)> = Vec::with_capacity(hidden.len() as usize);
    for c in hidden.iter() {
        let pos = if let Some(i) = s.deck_top.iter().position(|&t| t == c.0) {
            Pos::DeckTop(i)
        } else if s.deck.contains(c) {
            Pos::Deck
        } else if s.tucked.contains(c) {
            Pos::Tucked
        } else if s.limbo.contains(c) {
            Pos::Limbo
        } else if s.aside.contains(c) {
            Pos::Aside
        } else if s.drawn.contains(c) {
            Pos::Drawn
        } else if s.gift.contains(c) {
            Pos::Gift
        } else {
            Pos::Hand(s.seats().find(|&q| s.player(q).hand.contains(c)).expect("hidden card has a place"))
        };
        positions.push((pos, c));
    }
    let mut cards: Vec<CardId> = positions.iter().map(|&(_, c)| c).collect();
    cards.shuffle(rng);
    // Clear the hidden cards out, then put the shuffled ones back position by position.
    t.deck = t.deck.minus(&hidden);
    t.tucked = t.tucked.minus(&hidden);
    t.limbo = t.limbo.minus(&hidden);
    t.aside = t.aside.minus(&hidden);
    t.drawn = t.drawn.minus(&hidden);
    t.gift = t.gift.minus(&hidden);
    for q in 0..MAX_PLAYERS {
        t.players[q].hand = t.players[q].hand.minus(&hidden);
        t.players[q].seen = t.players[q].seen.minus(&hidden);
    }
    for (&(pos, old), &new) in positions.iter().zip(cards.iter()) {
        match pos {
            Pos::Deck => t.deck.insert(new),
            Pos::DeckTop(i) => {
                t.deck.insert(new);
                t.deck_top[i] = new.0;
            }
            Pos::Tucked => t.tucked.insert(new),
            Pos::Limbo => t.limbo.insert(new),
            Pos::Aside => t.aside.insert(new),
            Pos::Drawn => t.drawn.insert(new),
            Pos::Gift => t.gift.insert(new),
            Pos::Hand(q) => t.players[q.idx()].hand.insert(new),
        }
        // Whoever privately knew the old card at this position knows the new
        // one. Nobody privately knows a card in the deck.
        if matches!(pos, Pos::Deck) {
            continue;
        }
        for q in 0..MAX_PLAYERS {
            if s.players[q].seen.contains(old) {
                t.players[q].seen.insert(new);
            }
        }
    }

    determinize_bonus(s, o, &mut t, rng);
    t
}

/// The bonus-card half of `determinize` (shared by `determinize_fast`).
fn determinize_bonus<R: Rng>(s: &GameState, o: Seat, t: &mut GameState, rng: &mut R) {
    // ---- bonus cards ---------------------------------------------------
    let hb = hidden_bonus(s, o);
    let mut bpos: Vec<(u8 /* 0 deck, 1 limbo, 2+q hand */, BonusId)> = Vec::new();
    for b in hb.iter() {
        let pos = if s.bonus_deck.contains(b) {
            0
        } else if s.bonus_limbo.contains(b) {
            1
        } else {
            2 + s.seats().find(|&q| s.player(q).bonus.contains(b)).expect("bonus has a place").0
        };
        bpos.push((pos, b));
    }
    let mut bcards: Vec<BonusId> = bpos.iter().map(|&(_, b)| b).collect();
    bcards.shuffle(rng);
    t.bonus_deck.0 &= !hb.0;
    t.bonus_limbo.0 &= !hb.0;
    for q in 0..MAX_PLAYERS {
        t.players[q].bonus.0 &= !hb.0;
        t.players[q].bonus_seen.0 &= !hb.0;
    }
    for q in 0..MAX_PLAYERS {
        t.players[q].gave_bonus.0 &= !hb.0;
    }
    for (&(pos, old), &new) in bpos.iter().zip(bcards.iter()) {
        match pos {
            0 => t.bonus_deck.insert(new),
            1 => t.bonus_limbo.insert(new),
            k => t.players[(k - 2) as usize].bonus.insert(new),
        }
        for q in 0..MAX_PLAYERS {
            if s.players[q].bonus_seen.contains(old) {
                t.players[q].bonus_seen.insert(new);
            }
            if s.players[q].gave_bonus.contains(old) {
                t.players[q].gave_bonus.insert(new);
            }
        }
    }
    // A pending frame that names a hidden bonus card (Magenta Petrel's card
    // to give, chosen before the recipient) follows that card's position.
    for f in t.stack.iter_mut_from_top() {
        if let crate::frame::Frame::Power(crate::power::PFrame::Promo(crate::power::XFrame::PetrelGive { stage: 1, b, .. })) = f {
            if let Some(i) = bpos.iter().position(|&(_, old)| old.0 == *b) {
                *b = bcards[i].0;
            }
        }
    }
}

/// `determinize` with the same distribution, cheaper (`fastdet=1`): only the
/// hidden cards that end up outside the deck (hands, tucked, limbo, ...) are
/// drawn, by a partial Fisher-Yates shuffle; the rest go to the deck, which is
/// a set (draws from it are chance events). `determinize` shuffles every
/// hidden card and puts the deck's share in the deck, so both give each
/// non-deck position a uniformly random distinct hidden card. The random
/// stream differs, so the two are not interchangeable bit for bit.
pub fn determinize_fast<R: Rng>(s: &GameState, o: Seat, rng: &mut R) -> GameState {
    let mut t = *s;
    own_plan_only(&mut t, o);
    let hidden = hidden_birds(s, o);
    let mut pool: Vec<CardId> = Vec::with_capacity(hidden.len() as usize);
    let mut fixed: Vec<(Pos, CardId)> = Vec::new();
    for c in hidden.iter() {
        pool.push(c);
        let pos = if let Some(i) = s.deck_top.iter().position(|&t| t == c.0) {
            Pos::DeckTop(i)
        } else if s.deck.contains(c) {
            continue;
        } else if s.tucked.contains(c) {
            Pos::Tucked
        } else if s.limbo.contains(c) {
            Pos::Limbo
        } else if s.aside.contains(c) {
            Pos::Aside
        } else if s.drawn.contains(c) {
            Pos::Drawn
        } else if s.gift.contains(c) {
            Pos::Gift
        } else {
            Pos::Hand(s.seats().find(|&q| s.player(q).hand.contains(c)).expect("hidden card has a place"))
        };
        fixed.push((pos, c));
    }
    let (chosen, rest) = pool.partial_shuffle(rng, fixed.len());
    t.deck = t.deck.minus(&hidden);
    t.tucked = t.tucked.minus(&hidden);
    t.limbo = t.limbo.minus(&hidden);
    t.aside = t.aside.minus(&hidden);
    t.drawn = t.drawn.minus(&hidden);
    t.gift = t.gift.minus(&hidden);
    for q in 0..MAX_PLAYERS {
        t.players[q].hand = t.players[q].hand.minus(&hidden);
        t.players[q].seen = t.players[q].seen.minus(&hidden);
    }
    for &c in rest.iter() {
        t.deck.insert(c);
    }
    for (&(pos, old), &new) in fixed.iter().zip(chosen.iter()) {
        match pos {
            Pos::Deck => unreachable!(),
            Pos::DeckTop(i) => {
                t.deck.insert(new);
                t.deck_top[i] = new.0;
            }
            Pos::Tucked => t.tucked.insert(new),
            Pos::Limbo => t.limbo.insert(new),
            Pos::Aside => t.aside.insert(new),
            Pos::Drawn => t.drawn.insert(new),
            Pos::Gift => t.gift.insert(new),
            Pos::Hand(q) => t.players[q.idx()].hand.insert(new),
        }
        for q in 0..MAX_PLAYERS {
            if s.players[q].seen.contains(old) {
                t.players[q].seen.insert(new);
            }
        }
    }
    determinize_bonus(s, o, &mut t, rng);
    t
}

/// The parts of the state `o` can see, for checking that determinization
/// never changes them (and, later, for the network encoder).
pub fn view(s: &GameState, o: Seat) -> GameState {
    let mut v = *s;
    own_plan_only(&mut v, o);
    let hidden = hidden_birds(s, o);
    let hb = hidden_bonus(s, o);
    v.deck = v.deck.minus(&hidden);
    v.tucked = v.tucked.minus(&hidden);
    v.limbo = v.limbo.minus(&hidden);
    v.aside = v.aside.minus(&hidden);
    v.drawn = v.drawn.minus(&hidden);
    v.gift = v.gift.minus(&hidden);
    for q in 0..MAX_PLAYERS {
        v.players[q].hand = v.players[q].hand.minus(&hidden);
        // Only what `o` still knows: a card it once saw that went back into
        // the deck (a known top card shuffled in, §PR-2.2) is hidden again.
        v.players[q].seen = if q == o.idx() { v.players[q].seen.minus(&hidden) } else { CardSet::EMPTY };
        v.players[q].bonus.0 &= !hb.0;
        v.players[q].bonus_seen = if q == o.idx() { v.players[q].bonus_seen } else { BonusSet::EMPTY };
    }
    v.bonus_deck.0 &= !hb.0;
    v.bonus_limbo.0 &= !hb.0;
    for q in 0..MAX_PLAYERS {
        if q != o.idx() {
            v.players[q].gave_bonus = BonusSet::EMPTY;
        }
    }
    for t in v.deck_top.iter_mut() {
        if *t != NO_BIRD && hidden.contains(CardId(*t)) {
            *t = TOP_HIDDEN;
        }
    }
    v
}
