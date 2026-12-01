//! The turn engine: node kinds, legal steps, step and chance application.
//!
//! Public contract (DESIGN.md §3):
//! `new_game` → loop { match `node` { Decision(seat) → pick from `legal_steps`,
//! `apply_step`; Chance → `sample_chance`/`chance_outcomes`, `apply_chance`;
//! Terminal } }. After every application the engine `settle`s: it runs
//! automatic frames until the next decision, chance event, or game end.

use crate::cardset::{BonusSet, CardSet};
use crate::data::powers::Power;
use crate::data::{self, bird, BONUS_CARDS, EGG_COST, GOAL_TILES, MAT_BONUS, MAT_GAIN, N_BONUS};
use crate::frame::*;
use crate::ids::*;
use crate::pay;
use crate::power;
use crate::score;
use crate::state::*;
use rand::Rng;
use smallvec::SmallVec;

pub type Steps = SmallVec<[Step; 32]>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Node {
    Decision(Seat),
    Chance,
    Terminal,
}

const CORE_FOOD_TYPES: u8 = 0b11111;
const TURNS_PER_ROUND: [u8; 4] = [8, 7, 6, 5];

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

pub fn new_game(cfg: Config) -> GameState {
    assert!(cfg.has_set(data::Set::Core), "core set required");
    let empty_player = Player {
        food: [0; N_FOOD],
        mat: [[MatSlot::EMPTY; ROW_LEN]; 3],
        row_len: [0; 3],
        hand: CardSet::EMPTY,
        hand_public: CardSet::EMPTY,
        bonus: BonusSet::EMPTY,
        cubes: 0,
        cubes_on: [0; 4],
        eot_pink: 0,
        goal_points: [0; 4],
        pink_spent: 0,
        seen: CardSet::EMPTY,
        bonus_seen: BonusSet::EMPTY,
        setup_food: [0; N_FOOD],
    };
    let mut bonus_deck = BonusSet::EMPTY;
    for i in 0..N_BONUS {
        if cfg.has_set(BONUS_CARDS[i].set) {
            bonus_deck.insert(BonusId(i as u8));
        }
    }
    let mut s = GameState {
        cfg,
        round: 0,
        first: Seat(0),
        active: Seat(0),
        turns_this_round: 0,
        deck: GameState::all_birds_in_game(&cfg),
        discard: CardSet::EMPTY,
        limbo: CardSet::EMPTY,
        tucked: CardSet::EMPTY,
        tucked_public: CardSet::EMPTY,
        tray: [NO_BIRD; 3],
        bonus_deck,
        bonus_discard: BonusSet::EMPTY,
        bonus_limbo: BonusSet::EMPTY,
        feeder: [0; N_FACES],
        goals: [data::Goal::TotalBirds; 4],
        goal_tiles_used: 0,
        players: [empty_player; MAX_PLAYERS],
        stack: Stack::new(),
        eot_discards: 0,
        action_rodent: false,
        aside: CardSet::EMPTY,
        aside_keeps: 0,
        drawn: CardSet::EMPTY,
        drawn_owner: Seat(0),
        held_public: CardSet::EMPTY,
        turn_gained: 0,
        pending_tuck: 0,
        round_end: false,
        over: false,
    };
    for p in 0..cfg.n_players as usize {
        // 1 of each core food (RULES-CORE §2.4).
        s.players[p].food = [1, 1, 1, 1, 1, 0];
    }
    // Frames run last-pushed-first, so push the setup sequence in reverse.
    // Order: goals, first player, feeder, tray, deals, keep decisions, done.
    s.stack.push(Frame::SetupDone);
    // Keep decisions are pushed by PickFirst once seat order is known.
    for p in (0..cfg.n_players).rev() {
        for _ in 0..2 {
            s.stack.push(Frame::DrawBonus { p: Seat(p), to_limbo: false });
        }
        for _ in 0..5 {
            s.stack.push(Frame::DrawDeck { dest: DrawDest::Deal(Seat(p)) });
        }
    }
    for k in (0..3).rev() {
        s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k) });
    }
    s.stack.push(Frame::RollFeeder);
    s.stack.push(Frame::PickFirst);
    for r in (0..4).rev() {
        s.stack.push(Frame::PickGoal { round: r });
    }
    settle(&mut s);
    s
}

// ---------------------------------------------------------------------------
// Node kind
// ---------------------------------------------------------------------------

pub fn node(s: &GameState) -> Node {
    match s.stack.top() {
        None => Node::Terminal,
        Some(f) => match *f {
            Frame::PickGoal { .. }
            | Frame::PickFirst
            | Frame::RollFeeder
            | Frame::DrawDeck { .. }
            | Frame::DrawBonus { .. }
            | Frame::RollOutside { .. } => Node::Chance,
            f => Node::Decision(decision_mover(s, &f).expect("settle left an automatic frame on top")),
        },
    }
}

fn decision_mover(s: &GameState, f: &Frame) -> Option<Seat> {
    Some(match *f {
        Frame::SetupDiscardBird { p, .. }
        | Frame::SetupDiscardFood { p, .. }
        | Frame::SetupKeepBonus { p }
        | Frame::PlayPick { p, .. }
        | Frame::PlayHabitat { p, .. }
        | Frame::PlayEggs { p, .. }
        | Frame::PlayFood { p, .. }
        | Frame::PlayCards { p, .. }
        | Frame::TealPick { p, .. }
        | Frame::TakeDice { p, .. }
        | Frame::FoodBonus { p }
        | Frame::LayEggs { p, .. }
        | Frame::EggBonus { p, .. }
        | Frame::DrawCards { p, .. }
        | Frame::CardBonus { p }
        | Frame::OfferBrown { p, .. } => p,
        Frame::ChooseAction | Frame::EndTurnDiscard { .. } | Frame::AsideKeep { .. } => s.active,
        Frame::Power(pf) => return power::mover(s, &pf),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Queries used by several frames
// ---------------------------------------------------------------------------

fn slot_index(h: Habitat, c: usize) -> u8 {
    (h as usize * ROW_LEN + c) as u8
}

fn slot_of(i: u8) -> (Habitat, usize) {
    (Habitat::from_index(i as usize / ROW_LEN), i as usize % ROW_LEN)
}

/// The food cost of `card` with `rodent_cards` of its [rodent] paid with
/// cards instead (Bonelli's Eagle family, RULES-EUROPEAN §EU-7.2).
pub fn food_cost(card: CardId, rodent_cards: u8) -> data::Cost {
    let mut cost = bird(card).cost;
    cost.food[Food::Rodent as usize] -= rodent_cards;
    cost
}

/// How many [rodent] of `card`'s cost `p` could pay with other hand cards.
fn max_rodent_cards(s: &GameState, p: Seat, card: CardId) -> u8 {
    let b = bird(card);
    if !b.cost.alt || power::power_of(card) != Power::PayRodentsWithCards {
        return 0;
    }
    let others = s.player(p).hand.len() - s.player(p).hand.contains(card) as u32;
    (b.cost.food[Food::Rodent as usize] as u32).min(others) as u8
}

/// Can `p` play `card` into `h` right now, paying its costs (RULES-CORE §4.3)?
pub fn can_play_into(s: &GameState, p: Seat, card: CardId, h: Habitat) -> bool {
    let pl = s.player(p);
    let b = bird(card);
    if !b.lives_in(h) {
        return false;
    }
    let c = pl.spaces_in(h);
    c < ROW_LEN
        && pl.total_eggs() >= EGG_COST[c] as u32
        && pay::can_pay(&food_cost(card, max_rodent_cards(s, p, card)), &power::eff_food(s, p), CORE_FOOD_TYPES)
}

/// Can `card` be played on top of one of `p`'s birds in `h` (Common Buzzard
/// family, §EU-7.1)? It must be able to live there.
fn can_play_on_top(s: &GameState, p: Seat, card: CardId, h: Habitat) -> bool {
    let b = bird(card);
    b.cost.alt && b.lives_in(h) && s.player(p).birds_in(h) > 0 && power::power_of(card) == Power::PlayOnTop
}

fn src_allows(src: PlaySrc, h: Habitat) -> bool {
    match src {
        PlaySrc::Action | PlaySrc::Any => true,
        PlaySrc::Extra(x) => x == h,
    }
}

/// Can `p` play `card` from `src` at all? Same answer as trying
/// `can_play_into` / `can_play_on_top` for every allowed habitat, but the
/// habitat-independent checks (eggs, food) run once.
pub fn playable(s: &GameState, p: Seat, card: CardId, src: PlaySrc) -> bool {
    let b = bird(card);
    if b.cost.alt && HABITATS.iter().any(|&h| src_allows(src, h) && can_play_on_top(s, p, card, h)) {
        return true;
    }
    let pl = s.player(p);
    let mut eggs = None;
    let room = HABITATS.iter().any(|&h| {
        if !src_allows(src, h) || !b.lives_in(h) {
            return false;
        }
        let c = pl.spaces_in(h);
        c < ROW_LEN && *eggs.get_or_insert_with(|| pl.total_eggs()) >= EGG_COST[c] as u32
    });
    room && pay::can_pay(&food_cost(card, max_rodent_cards(s, p, card)), &power::eff_food(s, p), CORE_FOOD_TYPES)
}

/// Eggs on `p`'s birds in slots with index >= `from`.
fn eggs_from(pl: &Player, from: u8) -> u32 {
    (from..15)
        .map(|i| {
            let (h, c) = slot_of(i);
            if c < pl.birds_in(h) {
                pl.slot(h, c).eggs as u32
            } else {
                0
            }
        })
        .sum()
}

fn discard_from_hand(s: &mut GameState, p: Seat, c: CardId) {
    let pl = s.player_mut(p);
    debug_assert!(pl.hand.contains(c));
    pl.hand.remove(c);
    pl.hand_public.remove(c);
    s.discard.insert(c);
}

/// The deck to draw from: if it is empty but the discard pile is not, the
/// discard pile is reshuffled first (RULES-CORE §7.2).
fn draw_pool(s: &GameState) -> CardSet {
    if s.deck.is_empty() {
        s.discard
    } else {
        s.deck
    }
}

fn bonus_pool(s: &GameState) -> BonusSet {
    if s.bonus_deck.is_empty() {
        s.bonus_discard
    } else {
        s.bonus_deck
    }
}

/// Remove `c` from the deck (reshuffling first if needed), and reshuffle the
/// moment the deck is emptied (RB p.9).
fn take_from_deck(s: &mut GameState, c: CardId) {
    if s.deck.is_empty() {
        s.deck = s.discard;
        s.discard = CardSet::EMPTY;
    }
    assert!(s.deck.contains(c), "drawn card not in deck");
    s.deck.remove(c);
    if s.deck.is_empty() {
        s.deck = s.discard;
        s.discard = CardSet::EMPTY;
    }
}

// ---------------------------------------------------------------------------
// Legal steps
// ---------------------------------------------------------------------------

pub fn legal_steps(s: &GameState) -> Steps {
    let out = legal_steps_unchecked(s);
    debug_assert!(!out.is_empty(), "decision with no legal steps: {:?}", s.stack.top());
    out
}

fn legal_steps_unchecked(s: &GameState) -> Steps {
    let mut out = Steps::new();
    let f = *s.stack.top().expect("no frame");
    match f {
        Frame::SetupDiscardBird { p, min_id } => {
            let pl = s.player(p);
            // `seen` marks the discards already chosen (applied at SetupDone).
            for c in pl.hand.minus(&pl.seen).iter().filter(|c| c.0 >= min_id) {
                out.push(Step::Card(c));
            }
            out.push(Step::Stop);
        }
        Frame::SetupDiscardFood { p, left, min } => {
            let pl = s.player(p);
            let have: SmallVec<[u8; N_FOOD]> = (0..N_FOOD).map(|i| pl.food[i] - pl.setup_food[i]).collect();
            // Types go non-decreasing (discards commute), so a type is legal
            // only if enough tokens of it and later types remain to finish.
            for fi in min as usize..N_FOOD {
                let rest: u32 = have[fi..].iter().map(|&k| k as u32).sum();
                if have[fi] > 0 && rest >= left as u32 {
                    out.push(Step::Food(Food::from_index(fi)));
                }
            }
        }
        Frame::SetupKeepBonus { p } => {
            let pl = s.player(p);
            for b in BonusSet(pl.bonus.0 & !pl.bonus_seen.0).iter() {
                out.push(Step::Bonus(b));
            }
        }
        Frame::ChooseAction => {
            // Playing a bird is chosen by naming the bird: the choice of
            // action and of card is one decision (it also keeps a determinized
            // opponent from having "chosen to play" with no playable bird).
            for c in s.player(s.active).hand.iter() {
                if playable(s, s.active, c, PlaySrc::Action) {
                    out.push(Step::Card(c));
                }
            }
            out.push(Step::Action(ActionKind::GainFood as u8));
            out.push(Step::Action(ActionKind::LayEggs as u8));
            out.push(Step::Action(ActionKind::DrawCards as u8));
        }
        Frame::PlayPick { p, src } => {
            for c in s.player(p).hand.iter() {
                if playable(s, p, c, src) {
                    out.push(Step::Card(c));
                }
            }
            if matches!(src, PlaySrc::Extra(_) | PlaySrc::Any) {
                out.push(Step::Stop);
            }
        }
        Frame::PlayHabitat { p, card, src } => {
            for h in HABITATS {
                if src_allows(src, h) && can_play_into(s, p, CardId(card), h) {
                    out.push(Step::Habitat(h));
                }
            }
            // On top of one of your birds instead of paying (§EU-7.1).
            for h in HABITATS {
                if src_allows(src, h) && can_play_on_top(s, p, CardId(card), h) {
                    for c in 0..s.player(p).birds_in(h) {
                        out.push(Step::Slot(h, c as u8));
                    }
                }
            }
        }
        Frame::PlayCards { p, card, used, min_id, .. } => {
            let card = CardId(card);
            let rodents = bird(card).cost.food[Food::Rodent as usize];
            let eff = power::eff_food(s, p);
            let others: SmallVec<[CardId; 16]> =
                s.player(p).hand.iter().filter(|&c| c != card && c.0 >= min_id).collect();
            if used < rodents {
                for (i, &c) in others.iter().enumerate() {
                    // Paying with c must leave a completable payment: the most
                    // cards that could still follow, then the food.
                    let more = ((others.len() - i - 1) as u8).min(rodents - used - 1);
                    if pay::can_pay(&food_cost(card, used + 1 + more), &eff, CORE_FOOD_TYPES) {
                        out.push(Step::Card(c));
                    }
                }
            }
            if pay::can_pay(&food_cost(card, used), &eff, CORE_FOOD_TYPES) {
                out.push(Step::Stop);
            }
        }
        Frame::PlayEggs { p, left, min_slot, .. } => {
            let pl = s.player(p);
            for i in min_slot..15 {
                let (h, c) = slot_of(i);
                if c < pl.birds_in(h) && pl.slot(h, c).eggs > 0 && eggs_from(pl, i) >= left as u32 {
                    out.push(Step::Slot(h, c as u8));
                }
            }
        }
        Frame::PlayFood { p, card, paid, min, rodent_cards, .. } => {
            let mut orig = power::eff_food(s, p);
            for i in 0..N_FOOD {
                orig[i] += paid[i];
            }
            let pays = pay::payments(&food_cost(CardId(card), rodent_cards), &orig, CORE_FOOD_TYPES);
            for fi in min as usize..N_FOOD {
                let mut next = paid;
                next[fi] += 1;
                // Paying in non-decreasing type order: every type below `fi`
                // must already be complete for some payment that extends `next`.
                if pays.iter().any(|q| (0..N_FOOD).all(|i| q[i] >= next[i] && (i >= fi || q[i] == next[i]))) {
                    out.push(Step::Food(Food::from_index(fi)));
                }
            }
        }
        Frame::TakeDice { stop, .. } => {
            for face in FACES {
                if s.feeder[face as usize] == 0 {
                    continue;
                }
                if face == Face::InvertebrateSeed {
                    out.push(Step::Die(face, Food::Invertebrate));
                    out.push(Step::Die(face, Food::Seed));
                } else {
                    out.push(Step::Die(face, Food::from_index(face as usize)));
                }
            }
            if s.feeder_uniform() {
                out.push(Step::Reset);
            }
            if stop {
                out.push(Step::Stop);
            }
        }
        Frame::FoodBonus { p } => {
            for c in s.player(p).hand.iter() {
                out.push(Step::Card(c));
            }
            out.push(Step::Stop);
        }
        Frame::LayEggs { p, min_slot, stop, .. } => {
            let pl = s.player(p);
            for i in min_slot..15 {
                let (h, c) = slot_of(i);
                if c < pl.birds_in(h) {
                    let sl = pl.slot(h, c);
                    if sl.eggs < bird(CardId(sl.bird)).egg_limit {
                        out.push(Step::Slot(h, c as u8));
                    }
                }
            }
            if stop || out.is_empty() {
                out.push(Step::Stop);
            }
        }
        Frame::EggBonus { p, min_slot } => {
            let pl = s.player(p);
            // Only worth offering if an egg can actually be laid (in canonical
            // order); paying food for a lost egg is legal but strictly dominated.
            let room = (min_slot..15).any(|i| {
                let (h, c) = slot_of(i);
                c < pl.birds_in(h) && pl.slot(h, c).eggs < bird(CardId(pl.slot(h, c).bird)).egg_limit
            });
            if room {
                for fi in 0..N_FOOD {
                    if power::avail(s, p, Food::from_index(fi)) > 0 {
                        out.push(Step::Food(Food::from_index(fi)));
                    }
                }
            }
            out.push(Step::Stop);
        }
        Frame::DrawCards { left, min_id, stop, .. } => {
            let pool = s.deck.len() + s.discard.len();
            let tray: SmallVec<[CardId; 3]> = s.tray_cards().collect();
            // A forced draw must not strand itself: after taking tray card t
            // (only higher ids remain takeable from the tray), enough cards
            // must be left to finish, as far as cards exist at all.
            let need = (left as u32).min(tray.iter().filter(|c| c.0 >= min_id).count() as u32 + pool).saturating_sub(1);
            for &c in &tray {
                let above = tray.iter().filter(|d| d.0 > c.0).count() as u32;
                if c.0 >= min_id && (stop || above + pool >= need) {
                    out.push(Step::Card(c));
                }
            }
            if !draw_pool(s).is_empty() {
                out.push(Step::Deck);
            }
            if stop {
                out.push(Step::Stop);
            }
        }
        Frame::CardBonus { p } => {
            let pl = s.player(p);
            // Dominated if there is nothing to draw.
            if !draw_pool(s).is_empty() || s.tray_cards().next().is_some() {
                for (h, c, sl) in pl.birds() {
                    if sl.eggs > 0 {
                        out.push(Step::Slot(h, c as u8));
                    }
                }
            }
            out.push(Step::Stop);
        }
        Frame::OfferBrown { .. } => {
            out.push(Step::Yes);
            out.push(Step::No);
        }
        Frame::AsideKeep { min_id } => {
            // Keep in ascending id (keeps commute), never stranding the rest.
            let need = (s.aside_keeps as u32).min(s.aside.iter().filter(|c| c.0 >= min_id).count() as u32).saturating_sub(1);
            for c in s.aside.iter().filter(|c| c.0 >= min_id) {
                if s.aside.iter().filter(|d| d.0 > c.0).count() as u32 >= need {
                    out.push(Step::Card(c));
                }
            }
        }
        Frame::TealPick { p, done } => {
            for (h, c, _) in s.player(p).birds() {
                let i = slot_index(h, c);
                if done >> i & 1 == 0 && power::teal_usable(s, p, h, c) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        Frame::EndTurnDiscard { min_id } => {
            // Ascending ids (discards commute), but never strand the rest:
            // after discarding c, enough higher cards must remain.
            let hand = s.player(s.active).hand;
            let need = (s.eot_discards as u32).min(hand.iter().filter(|c| c.0 >= min_id).count() as u32).saturating_sub(1);
            for c in hand.iter().filter(|c| c.0 >= min_id) {
                if hand.iter().filter(|d| d.0 > c.0).count() as u32 >= need {
                    out.push(Step::Card(c));
                }
            }
        }
        Frame::Power(pf) => power::legal(s, &pf, &mut out),
        _ => panic!("legal_steps on non-decision frame {f:?}"),
    }
    out
}

// ---------------------------------------------------------------------------
// Applying a decision
// ---------------------------------------------------------------------------

pub fn apply_step(s: &mut GameState, step: Step) {
    debug_assert!(legal_steps(s).contains(&step), "illegal step {step:?} at {:?}", s.stack.top());
    apply_step_raw(s, step);
    settle(s);
}

fn apply_step_raw(s: &mut GameState, step: Step) {
    let f = s.stack.pop().expect("no frame");
    match (f, step) {
        (Frame::SetupDiscardBird { p, .. }, Step::Card(c)) => {
            // Marked, not moved: applied at SetupDone with everyone else's
            // choices (simultaneous, RULES-CORE §2.5).
            s.player_mut(p).seen.insert(c);
            s.stack.push(Frame::SetupDiscardBird { p, min_id: c.0 + 1 });
        }
        (Frame::SetupDiscardBird { p, .. }, Step::Stop) => {
            let pl = s.player(p);
            let kept = pl.hand.minus(&pl.seen).len() as u8;
            s.stack.push(Frame::SetupKeepBonus { p });
            if kept > 0 {
                s.stack.push(Frame::SetupDiscardFood { p, left: kept, min: 0 });
            }
        }
        (Frame::SetupDiscardFood { p, left, .. }, Step::Food(fd)) => {
            s.player_mut(p).setup_food[fd as usize] += 1;
            if left > 1 {
                s.stack.push(Frame::SetupDiscardFood { p, left: left - 1, min: fd as u8 });
            }
        }
        (Frame::SetupKeepBonus { p }, Step::Bonus(keep)) => {
            for b in s.player(p).bonus.iter().collect::<SmallVec<[BonusId; 4]>>() {
                if b != keep {
                    s.player_mut(p).bonus_seen.insert(b); // discarded at SetupDone
                }
            }
        }
        (Frame::ChooseAction, Step::Action(a)) => {
            let p = s.active;
            s.player_mut(p).cubes -= 1;
            s.player_mut(p).cubes_on[a as usize] += 1;
            start_action(s, p, ACTIONS[a as usize]);
        }
        (Frame::ChooseAction, Step::Card(c)) => {
            let p = s.active;
            s.player_mut(p).cubes -= 1;
            s.player_mut(p).cubes_on[ActionKind::PlayBird as usize] += 1;
            s.player_mut(p).hand_public.insert(c); // revealed as it is played
            s.stack.push(Frame::PlayHabitat { p, card: c.0, src: PlaySrc::Action });
        }
        (Frame::PlayPick { p, src }, Step::Card(c)) => {
            // Choosing a bird to play reveals it (it is on its way to the mat).
            s.player_mut(p).hand_public.insert(c);
            match src {
                PlaySrc::Extra(h) if !can_play_on_top(s, p, c, h) => begin_payment(s, p, c, h, src),
                _ => s.stack.push(Frame::PlayHabitat { p, card: c.0, src }),
            }
        }
        (Frame::PlayPick { .. }, Step::Stop) => {}
        (Frame::PlayHabitat { p, card, src }, Step::Habitat(h)) => begin_payment(s, p, CardId(card), h, src),
        (Frame::PlayHabitat { p, card, src }, Step::Slot(h, c)) => {
            s.stack.push(Frame::PlaceOnTop { p, card, h, c, src });
        }
        (Frame::PlayCards { p, card, h, used, src, .. }, Step::Card(c)) => {
            // The card is paid now and tucked behind the bird once it is
            // placed (`PlaceBird::tuck`).
            let was_public = s.player(p).hand_public.contains(c);
            let pl = s.player_mut(p);
            pl.hand.remove(c);
            pl.hand_public.remove(c);
            s.tucked.insert(c);
            if was_public {
                s.tucked_public.insert(c);
            } else {
                s.player_mut(p).seen.insert(c);
            }
            let rodents = bird(CardId(card)).cost.food[Food::Rodent as usize];
            let more = s.player(p).hand.iter().any(|d| d.0 > c.0 && d.0 != card);
            if used + 1 < rodents && more {
                s.stack.push(Frame::PlayCards { p, card, h, used: used + 1, min_id: c.0 + 1, src });
            } else {
                finish_card_payment(s, p, CardId(card), h, used + 1, src);
            }
        }
        (Frame::PlayCards { p, card, h, used, src, .. }, Step::Stop) => {
            finish_card_payment(s, p, CardId(card), h, used, src)
        }
        (Frame::PlayEggs { p, card, h, left, src, .. }, Step::Slot(eh, ec)) => {
            s.player_mut(p).slot_mut(eh, ec as usize).eggs -= 1;
            if left > 1 {
                let min_slot = slot_index(eh, ec as usize);
                s.stack.push(Frame::PlayEggs { p, card, h, left: left - 1, min_slot, src });
            }
        }
        (Frame::PlayFood { p, card, h, mut paid, src, rodent_cards, .. }, Step::Food(fd)) => {
            let fi = fd as usize;
            power::spend(s, p, fd);
            paid[fi] += 1;
            let mut orig = power::eff_food(s, p);
            for i in 0..N_FOOD {
                orig[i] += paid[i];
            }
            let pays = pay::payments(&food_cost(CardId(card), rodent_cards), &orig, CORE_FOOD_TYPES);
            if !pays.contains(&paid) {
                s.stack.push(Frame::PlayFood { p, card, h, paid, min: fi as u8, src, rodent_cards });
            }
        }
        (Frame::TakeDice { p, left, action, stop }, Step::Die(face, fd)) => {
            s.feeder[face as usize] -= 1;
            power::gain(s, p, fd, 1);
            if action && fd == Food::Rodent {
                s.action_rodent = true;
            }
            if left > 1 {
                s.stack.push(Frame::TakeDice { p, left: left - 1, action, stop });
            }
            if s.feeder_count() == 0 {
                s.stack.push(Frame::RollFeeder); // refill immediately (§6.2)
            }
        }
        (Frame::TakeDice { p, left, action, stop }, Step::Reset) => {
            s.stack.push(Frame::TakeDice { p, left, action, stop });
            s.stack.push(Frame::RollFeeder);
        }
        (Frame::TakeDice { .. }, Step::Stop) => {
            // Stopping early and then paying a card for another die is
            // strictly worse than taking that die for free: drop the bonus.
            if matches!(s.stack.top(), Some(Frame::FoodBonus { .. })) {
                s.stack.pop();
            }
        }
        (Frame::FoodBonus { p }, Step::Card(c)) => {
            discard_from_hand(s, p, c);
            s.stack.push(Frame::TakeDice { p, left: 1, action: true, stop: false });
        }
        (Frame::FoodBonus { .. }, Step::Stop) => {}
        (Frame::LayEggs { p, left, stop, .. }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs += 1;
            let here = slot_index(h, c as usize);
            if left > 1 {
                s.stack.push(Frame::LayEggs { p, left: left - 1, min_slot: here, stop });
            } else if let Some(Frame::EggBonus { min_slot, .. }) = s.stack.top_mut() {
                *min_slot = here; // the bonus egg continues the canonical order
            }
        }
        (Frame::LayEggs { .. }, Step::Stop) => {
            // Stopping early, then paying food for an egg: strictly worse.
            if matches!(s.stack.top(), Some(Frame::EggBonus { .. })) {
                s.stack.pop();
            }
        }
        (Frame::EggBonus { p, min_slot }, Step::Food(fd)) => {
            power::spend(s, p, fd);
            s.stack.push(Frame::LayEggs { p, left: 1, min_slot, stop: false });
        }
        (Frame::EggBonus { .. }, Step::Stop) => {}
        (Frame::DrawCards { p, left, eot, stop, to, .. }, Step::Card(c)) => {
            let k = s.tray.iter().position(|&b| b == c.0).expect("tray card");
            s.tray[k] = NO_BIRD;
            match to {
                DrawTo::Hand => {
                    let pl = s.player_mut(p);
                    pl.hand.insert(c);
                    pl.hand_public.insert(c);
                }
                DrawTo::Aside => {
                    s.aside.insert(c);
                    s.held_public.insert(c);
                }
                DrawTo::Drawn => {
                    s.drawn.insert(c);
                    s.held_public.insert(c);
                }
            }
            if eot {
                s.eot_discards += 1; // "if you do" (RULES-CORE §4.7)
            }
            if left > 1 {
                s.stack.push(Frame::DrawCards { p, left: left - 1, min_id: c.0 + 1, eot: false, stop, to });
            }
        }
        (Frame::DrawCards { p, left, eot, stop, to, .. }, Step::Deck) => {
            if eot {
                s.eot_discards += 1;
            }
            if left > 1 {
                s.stack.push(Frame::DrawCards { p, left: left - 1, min_id: 0, eot: false, stop, to });
            }
            let dest = match to {
                DrawTo::Hand => DrawDest::Hand(p),
                DrawTo::Aside => DrawDest::Aside(p),
                DrawTo::Drawn => DrawDest::Drawn(p),
            };
            s.stack.push(Frame::DrawDeck { dest });
        }
        (Frame::DrawCards { .. }, Step::Stop) => {
            // Stopping early, then paying an egg for a card: strictly worse.
            if matches!(s.stack.top(), Some(Frame::CardBonus { .. })) {
                s.stack.pop();
            }
        }
        (Frame::CardBonus { p }, Step::Slot(h, c)) => {
            s.player_mut(p).slot_mut(h, c as usize).eggs -= 1;
            s.stack.push(Frame::DrawCards { p, left: 1, min_id: 0, eot: false, stop: false, to: DrawTo::Hand });
        }
        (Frame::CardBonus { .. }, Step::Stop) => {}
        (Frame::OfferBrown { p, h, col }, Step::Yes) => power::push_brown(s, p, h, col as usize),
        (Frame::OfferBrown { .. }, Step::No) => {}
        (Frame::AsideKeep { .. }, Step::Card(c)) => {
            let p = s.active;
            s.aside.remove(c);
            s.player_mut(p).hand.insert(c);
            if s.held_public.contains(c) {
                s.held_public.remove(c);
                s.player_mut(p).hand_public.insert(c);
            }
            s.aside_keeps -= 1;
            if s.aside_keeps > 0 && !s.aside.is_empty() {
                s.stack.push(Frame::AsideKeep { min_id: c.0 + 1 });
            }
        }
        (Frame::TealPick { p, done }, Step::Slot(h, c)) => {
            s.stack.push(Frame::TealPick { p, done: done | 1 << slot_index(h, c as usize) });
            power::push_teal(s, p, h, c as usize);
        }
        (Frame::TealPick { .. }, Step::Stop) => {}
        (Frame::EndTurnDiscard { .. }, Step::Card(c)) => {
            let p = s.active;
            discard_from_hand(s, p, c);
            s.eot_discards -= 1;
            if s.eot_discards > 0 && !s.player(p).hand.is_empty() {
                s.stack.push(Frame::EndTurnDiscard { min_id: c.0 + 1 });
            }
        }
        (Frame::Power(pf), st) => power::apply(s, pf, st),
        (f, st) => panic!("step {st:?} does not apply to {f:?}"),
    }
}

fn start_action(s: &mut GameState, p: Seat, a: ActionKind) {
    let pl = s.player(p);
    match a {
        ActionKind::PlayBird => s.stack.push(Frame::PlayPick { p, src: PlaySrc::Action }),
        ActionKind::GainFood => {
            let c = pl.spaces_in(Habitat::Forest);
            s.action_rodent = false;
            s.stack.push(Frame::ActivateRow { p, h: Habitat::Forest, col: c as i8 - 1 });
            s.stack.push(Frame::PinkAfterAction { action: a });
            if MAT_BONUS[c] {
                s.stack.push(Frame::FoodBonus { p });
            }
            s.stack.push(Frame::TakeDice { p, left: MAT_GAIN[0][c], action: true, stop: true });
        }
        ActionKind::LayEggs => {
            let c = pl.spaces_in(Habitat::Grassland);
            s.stack.push(Frame::ActivateRow { p, h: Habitat::Grassland, col: c as i8 - 1 });
            s.stack.push(Frame::PinkAfterAction { action: a });
            if MAT_BONUS[c] {
                s.stack.push(Frame::EggBonus { p, min_slot: 0 });
            }
            s.stack.push(Frame::LayEggs { p, left: MAT_GAIN[1][c], min_slot: 0, stop: true });
        }
        ActionKind::DrawCards => {
            let c = pl.spaces_in(Habitat::Wetland);
            s.stack.push(Frame::ActivateRow { p, h: Habitat::Wetland, col: c as i8 - 1 });
            s.stack.push(Frame::PinkAfterAction { action: a });
            if MAT_BONUS[c] {
                s.stack.push(Frame::CardBonus { p });
            }
            s.stack.push(Frame::DrawCards { p, left: MAT_GAIN[2][c], min_id: 0, eot: false, stop: true, to: DrawTo::Hand });
        }
    }
}

/// After choosing the bird and habitat: eggs, then cards for [rodent]
/// (§EU-7.2), then food, then placement.
fn begin_payment(s: &mut GameState, p: Seat, card: CardId, h: Habitat, src: PlaySrc) {
    let c = s.player(p).spaces_in(h);
    s.stack.push(Frame::PlaceBird { p, card: card.0, h, src, tuck: 0 });
    if max_rodent_cards(s, p, card) > 0 {
        s.stack.push(Frame::PlayCards { p, card: card.0, h, used: 0, min_id: 0, src });
    } else if !bird(card).cost.is_free() {
        s.stack.push(Frame::PlayFood { p, card: card.0, h, paid: [0; N_FOOD], min: 0, src, rodent_cards: 0 });
    }
    if EGG_COST[c] > 0 {
        s.stack.push(Frame::PlayEggs { p, card: card.0, h, left: EGG_COST[c], min_slot: 0, src });
    }
}

/// The [rodent] paid with cards are settled: record the tucks on the pending
/// placement and pay the rest of the cost in food.
fn finish_card_payment(s: &mut GameState, p: Seat, card: CardId, h: Habitat, used: u8, src: PlaySrc) {
    if let Some(Frame::PlaceBird { tuck, .. }) = s.stack.top_mut() {
        *tuck = used;
    }
    if !food_cost(card, used).is_free() {
        s.stack.push(Frame::PlayFood { p, card: card.0, h, paid: [0; N_FOOD], min: 0, src, rodent_cards: used });
    }
}

// ---------------------------------------------------------------------------
// Chance
// ---------------------------------------------------------------------------

/// The exact outcome distribution at a chance node.
pub fn chance_outcomes(s: &GameState) -> Vec<(Outcome, f64)> {
    match *s.stack.top().expect("no frame") {
        Frame::PickGoal { .. } => {
            let free: Vec<u8> = (0..GOAL_TILES.len() as u8)
                .filter(|&t| s.goal_tiles_used >> t & 1 == 0 && s.cfg.has_set(GOAL_TILES[t as usize].0))
                .collect();
            let p = 1.0 / (free.len() * 2) as f64;
            free.iter().flat_map(|&t| [(Outcome::Goal(t, false), p), (Outcome::Goal(t, true), p)]).collect()
        }
        Frame::PickFirst => {
            let n = s.n();
            (0..n).map(|k| (Outcome::Seat(Seat(k)), 1.0 / n as f64)).collect()
        }
        Frame::RollFeeder => dice_distribution(5),
        Frame::DrawDeck { .. } => {
            let pool = draw_pool(s);
            if pool.is_empty() {
                return vec![(Outcome::Nothing, 1.0)];
            }
            let p = 1.0 / pool.len() as f64;
            pool.iter().map(|c| (Outcome::Card(c), p)).collect()
        }
        Frame::DrawBonus { .. } => {
            let pool = bonus_pool(s);
            if pool.is_empty() {
                return vec![(Outcome::Nothing, 1.0)];
            }
            let p = 1.0 / pool.len() as f64;
            pool.iter().map(|b| (Outcome::Bonus(b), p)).collect()
        }
        Frame::RollOutside { effect: OutsideEffect::CacheEach, .. } => {
            // How many of n dice show one given face: binomial(n, 1/6).
            let n = 5 - s.feeder_count() as i32;
            let choose = |k: i32| (1..=k).fold(1.0f64, |a, i| a * (n - k + i) as f64 / i as f64);
            (0..=n)
                .map(|k| (Outcome::Count(k as u8), choose(k) * (1.0f64 / 6.0).powi(k) * (5.0f64 / 6.0).powi(n - k)))
                .collect()
        }
        Frame::RollOutside { .. } => {
            // Any of n dice showing one given face: 1 - (5/6)^n (§5.13).
            let n = 5 - s.feeder_count();
            let hit = 1.0 - (5.0f64 / 6.0).powi(n as i32);
            vec![(Outcome::Flag(true), hit), (Outcome::Flag(false), 1.0 - hit)]
        }
        f => panic!("chance_outcomes on {f:?}"),
    }
}

/// All face-count vectors for `n` fair 6-sided dice, with multinomial probabilities.
pub fn dice_distribution(n: u8) -> Vec<(Outcome, f64)> {
    let mut out = Vec::new();
    let mut counts = [0u8; N_FACES];
    fn fact(k: u8) -> f64 {
        (1..=k as u64).product::<u64>() as f64
    }
    fn rec(i: usize, left: u8, n: u8, counts: &mut [u8; N_FACES], out: &mut Vec<(Outcome, f64)>) {
        if i == N_FACES - 1 {
            counts[i] = left;
            let mut ways = fact(n);
            for &k in counts.iter() {
                ways /= fact(k);
            }
            out.push((Outcome::Dice(*counts), ways / 6f64.powi(n as i32)));
            return;
        }
        for k in 0..=left {
            counts[i] = k;
            rec(i + 1, left - k, n, counts, out);
        }
    }
    rec(0, n, n, &mut counts, &mut out);
    out
}

pub fn sample_chance<R: Rng>(s: &GameState, rng: &mut R) -> Outcome {
    match *s.stack.top().expect("no frame") {
        Frame::RollOutside { effect: OutsideEffect::CacheEach, .. } => {
            let n = 5 - s.feeder_count();
            Outcome::Count((0..n).filter(|_| rng.gen_range(0..6) == 0).count() as u8)
        }
        Frame::RollOutside { .. } => {
            let n = 5 - s.feeder_count();
            let hit = (0..n).any(|_| rng.gen_range(0..6) == 0);
            Outcome::Flag(hit)
        }
        Frame::RollFeeder => {
            let mut counts = [0u8; N_FACES];
            for _ in 0..5 {
                counts[rng.gen_range(0..N_FACES)] += 1;
            }
            Outcome::Dice(counts)
        }
        Frame::DrawDeck { .. } => {
            let pool = draw_pool(s);
            if pool.is_empty() {
                Outcome::Nothing
            } else {
                Outcome::Card(pool.nth(rng.gen_range(0..pool.len())))
            }
        }
        Frame::DrawBonus { .. } => {
            let pool = bonus_pool(s);
            if pool.is_empty() {
                Outcome::Nothing
            } else {
                Outcome::Bonus(pool.nth(rng.gen_range(0..pool.len())))
            }
        }
        _ => {
            let outs = chance_outcomes(s);
            let mut x: f64 = rng.gen();
            for (o, p) in &outs {
                if x < *p {
                    return *o;
                }
                x -= p;
            }
            outs.last().unwrap().0
        }
    }
}

pub fn apply_chance(s: &mut GameState, o: Outcome) {
    apply_chance_raw(s, o);
    settle(s);
}

fn apply_chance_raw(s: &mut GameState, o: Outcome) {
    let f = s.stack.pop().expect("no frame");
    match (f, o) {
        (Frame::PickGoal { round }, Outcome::Goal(t, side_b)) => {
            assert!(s.goal_tiles_used >> t & 1 == 0);
            s.goal_tiles_used |= 1 << t;
            let (_, a, b) = GOAL_TILES[t as usize];
            s.goals[round as usize] = if side_b { b } else { a };
        }
        (Frame::PickFirst, Outcome::Seat(p)) => {
            s.first = p;
            s.active = p;
            // Keep decisions in turn order from the first player, run after
            // the deals (which are already on the stack below this frame).
            // Insert them beneath the deal frames: pop the deals, push the
            // keeps, push the deals back.
            let mut above: SmallVec<[Frame; 40]> = SmallVec::new();
            while let Some(top) = s.stack.top() {
                if matches!(top, Frame::SetupDone) {
                    break;
                }
                above.push(s.stack.pop().unwrap());
            }
            let order: SmallVec<[Seat; 5]> = s.seats_from(p).collect();
            for &q in order.iter().rev() {
                s.stack.push(Frame::SetupDiscardBird { p: q, min_id: 0 });
            }
            for fr in above.into_iter().rev() {
                s.stack.push(fr);
            }
        }
        (Frame::RollFeeder, Outcome::Dice(d)) => {
            assert_eq!(d.iter().sum::<u8>(), 5);
            s.feeder = d;
        }
        (Frame::DrawDeck { dest }, Outcome::Card(c)) => {
            take_from_deck(s, c);
            match dest {
                DrawDest::Hand(p) | DrawDest::Deal(p) => s.player_mut(p).hand.insert(c),
                DrawDest::Tray(k) => s.tray[k as usize] = c.0,
                DrawDest::Tuck { p, slot } => {
                    let (h, col) = power::slot_of(slot);
                    s.player_mut(p).slot_mut(h, col).tucked += 1;
                    s.tucked.insert(c);
                    power::tucked_by(s, p);
                }
                DrawDest::Aside(_) => s.aside.insert(c),
                DrawDest::Drawn(_) => s.drawn.insert(c),
                DrawDest::Hunt { p, slot, below } => {
                    // Revealed to all (Q8). Success is decided by the card (Q5).
                    if bird(c).wingspan < below {
                        let (h, col) = power::slot_of(slot);
                        s.player_mut(p).slot_mut(h, col).tucked += 1;
                        s.tucked.insert(c);
                        s.tucked_public.insert(c);
                        power::predator_succeeded(s);
                        power::tucked_by(s, p);
                    } else {
                        s.discard.insert(c);
                    }
                }
                DrawDest::Pool => s.limbo.insert(c),
            }
        }
        (Frame::DrawBonus { p, to_limbo }, Outcome::Bonus(b)) => {
            if s.bonus_deck.is_empty() {
                s.bonus_deck = s.bonus_discard;
                s.bonus_discard = BonusSet::EMPTY;
            }
            assert!(s.bonus_deck.contains(b));
            s.bonus_deck.remove(b);
            if to_limbo {
                s.bonus_limbo.insert(b);
                s.player_mut(p).bonus_seen.insert(b);
            } else {
                s.player_mut(p).bonus.insert(b);
            }
        }
        (Frame::RollOutside { p, slot, food, effect }, Outcome::Flag(hit)) => {
            if hit {
                let (h, col) = power::slot_of(slot);
                let sl = s.player_mut(p).slot_mut(h, col);
                match effect {
                    OutsideEffect::LayEgg => {
                        if sl.eggs < bird(CardId(sl.bird)).egg_limit {
                            sl.eggs += 1;
                        }
                    }
                    _ => sl.cached[food as usize] += 1,
                }
                power::predator_succeeded(s);
            }
        }
        (Frame::RollOutside { p, slot, food, .. }, Outcome::Count(k)) => {
            if k > 0 {
                // "Gain that many and cache them" (§EU-7.1): gained, then cached.
                let (h, col) = power::slot_of(slot);
                s.player_mut(p).slot_mut(h, col).cached[food as usize] += k;
                if p == s.active && !s.round_end {
                    s.turn_gained |= 1 << food as u8;
                }
                power::predator_succeeded(s);
            }
        }
        (Frame::DrawDeck { .. } | Frame::DrawBonus { .. }, Outcome::Nothing) => {}
        (f, o) => panic!("outcome {o:?} does not apply to {f:?}"),
    }
}

// ---------------------------------------------------------------------------
// Automatic frames
// ---------------------------------------------------------------------------

/// Run automatic frames until a decision, a chance event, or the game ends.
pub fn settle(s: &mut GameState) {
    loop {
        settle_auto(s);
        if !s.cfg.auto_forced {
            return;
        }
        // Forced moves (Q13): one legal step, or one chance outcome.
        match node(s) {
            Node::Decision(_) => {
                let ls = legal_steps(s);
                if ls.len() != 1 {
                    return;
                }
                apply_step_raw(s, ls[0]);
            }
            Node::Chance => {
                // Only deck/bonus draws from a 1-card pool are ever certain.
                let single = match s.stack.top() {
                    Some(Frame::DrawDeck { .. }) => draw_pool(s).len() == 1,
                    Some(Frame::DrawBonus { .. }) => bonus_pool(s).len() == 1,
                    _ => false,
                };
                if !single {
                    return;
                }
                let o = chance_outcomes(s)[0].0;
                apply_chance_raw(s, o);
            }
            Node::Terminal => return,
        }
    }
}

/// Run automatic frames until a decision, a chance event, or the game ends.
fn settle_auto(s: &mut GameState) {
    loop {
        let Some(&f) = s.stack.top() else {
            return;
        };
        // A power that tucked has finished: open the tuck pink windows
        // before anything else continues (§EU-3.4). These frames mark the
        // boundaries between powers.
        if s.pending_tuck != 0
            && matches!(
                f,
                Frame::ActivateRow { .. }
                    | Frame::PinkAfterAction { .. }
                    | Frame::PinkAfterPlay { .. }
                    | Frame::EndTurn
                    | Frame::Power(power::PFrame::OfferPink { .. } | power::PFrame::PinkAuto { .. })
            )
        {
            power::open_tuck_pinks(s);
            continue;
        }
        match f {
            Frame::SetupDone => {
                s.stack.pop();
                // Apply every player's setup choices at once (simultaneous reveal).
                for p in 0..s.n() as usize {
                    let pl = &mut s.players[p];
                    let gone = pl.hand.intersect(&pl.seen);
                    pl.hand = pl.hand.minus(&gone);
                    pl.seen = CardSet::EMPTY;
                    for i in 0..N_FOOD {
                        pl.food[i] -= pl.setup_food[i];
                    }
                    pl.setup_food = [0; N_FOOD];
                    let bgone = pl.bonus.0 & pl.bonus_seen.0;
                    pl.bonus.0 &= !bgone;
                    pl.bonus_seen = BonusSet::EMPTY;
                    s.discard = s.discard.union(&gone);
                    s.bonus_discard.0 |= bgone;
                }
                start_round(s);
            }
            Frame::TurnStart => {
                s.stack.pop();
                let p = s.active;
                s.player_mut(p).pink_spent = 0;
                s.eot_discards = 0;
                s.action_rodent = false;
                s.turn_gained = 0;
                s.aside_keeps = 0;
                s.stack.push(Frame::EndTurn);
                s.stack.push(Frame::ChooseAction);
            }
            Frame::PlaceBird { p, card, h, src: _, tuck } => {
                s.stack.pop();
                let c = CardId(card);
                let pl = s.player_mut(p);
                pl.hand.remove(c);
                pl.hand_public.remove(c);
                assert!(pl.spaces_in(h) < ROW_LEN);
                let col = pl.birds_in(h);
                *pl.slot_mut(h, col) = MatSlot { bird: card, tucked: tuck, ..MatSlot::EMPTY };
                pl.row_len[h as usize] += 1;
                // Pinks fire after the white power and anything it chains
                // (RULES-CORE §4.3 step 6), so they go underneath.
                s.stack.push(Frame::PinkAfterPlay { h });
                if tuck > 0 {
                    // Paying with cards is tucking and a predator success (§EU-7.2).
                    power::predator_succeeded(s);
                    power::tucked_by(s, p);
                }
                power::push_when_played(s, p, h, col);
            }
            Frame::PlaceOnTop { p, card, h, c, src: _ } => {
                s.stack.pop();
                let cd = CardId(card);
                let pl = s.player_mut(p);
                pl.hand.remove(cd);
                pl.hand_public.remove(cd);
                // The covered bird becomes a tucked card (public: it was on the
                // mat); its tucks stay, its eggs and food are discarded (§EU-7.1).
                let old = *pl.slot(h, c as usize);
                *pl.slot_mut(h, c as usize) =
                    MatSlot { bird: card, tucked: old.tucked + 1, wide: old.wide, ..MatSlot::EMPTY };
                pl.pink_spent &= !(1 << slot_index(h, c as usize));
                s.tucked.insert(CardId(old.bird));
                s.tucked_public.insert(CardId(old.bird));
                s.stack.push(Frame::PinkAfterPlay { h });
                power::predator_succeeded(s);
                power::tucked_by(s, p);
                power::push_when_played(s, p, h, c as usize);
            }
            Frame::ActivateRow { p, h, col } => {
                s.stack.pop();
                let mut c = col;
                while c >= 0 {
                    if (c as usize) < s.player(p).birds_in(h) && power::brown_usable(s, p, h, c as usize) {
                        s.stack.push(Frame::ActivateRow { p, h, col: c - 1 });
                        s.stack.push(Frame::OfferBrown { p, h, col: c as u8 });
                        break;
                    }
                    c -= 1;
                }
            }
            Frame::PinkAfterAction { action } => {
                s.stack.pop();
                power::open_pink_after_action(s, action);
            }
            Frame::PinkAfterPlay { h } => {
                s.stack.pop();
                power::open_pink_after_play(s, h);
            }
            Frame::EndTurn => {
                let p = s.active;
                // Cards held aside: keep 1 per power, discard the rest (§EU-3.5).
                if !s.aside.is_empty() {
                    if s.aside_keeps > 0 {
                        s.stack.push(Frame::AsideKeep { min_id: 0 });
                        return;
                    }
                    let rest = s.aside;
                    s.discard = s.discard.union(&rest);
                    s.held_public = s.held_public.minus(&rest);
                    s.aside = CardSet::EMPTY;
                }
                if s.eot_discards > 0 {
                    if s.player(p).hand.is_empty() {
                        s.eot_discards = 0; // obligation lapses (§4.7)
                    } else {
                        s.stack.push(Frame::EndTurnDiscard { min_id: 0 });
                        return;
                    }
                }
                // Other players' pink effects "at the end of their turn", in
                // turn order from the active player's left (§EU-3.4).
                let n = s.n();
                if let Some(q) = (1..n).map(|k| Seat((p.0 + k) % n)).find(|&q| s.player(q).eot_pink != 0) {
                    let mask = s.player(q).eot_pink;
                    let slot = mask.trailing_zeros() as u8;
                    s.player_mut(q).eot_pink &= !(1 << slot);
                    power::push_eot_pink(s, q, slot);
                    continue;
                }
                // Refill the tray, one empty slot at a time (§4.7, §7.1).
                if let Some(k) = s.tray.iter().position(|&b| b == NO_BIRD) {
                    if !draw_pool(s).is_empty() {
                        s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k as u8) });
                        return;
                    }
                }
                s.stack.pop();
                s.turns_this_round += 1;
                if s.turns_this_round == s.n() * TURNS_PER_ROUND[s.round as usize] {
                    s.stack.push(Frame::RoundEnd);
                } else {
                    s.active = s.active.next(s.n());
                    s.stack.push(Frame::TurnStart);
                }
            }
            Frame::RoundEnd => {
                // Round-end (teal) powers first, in player order from the
                // round's first player (RULES-EUROPEAN §EU-2.1).
                s.stack.pop();
                s.round_end = true;
                s.pending_tuck = 0; // no turn: tucks trigger nothing (§EU-2.1)
                s.stack.push(Frame::RoundEndScore);
                let order: SmallVec<[Seat; 5]> = s.seats_from(s.first).collect();
                for &q in order.iter().rev() {
                    s.stack.push(Frame::TealPick { p: q, done: 0 });
                }
            }
            Frame::TealPick { .. } if legal_steps_unchecked(s).is_empty() => {
                s.stack.pop();
            }
            Frame::RoundEndScore => {
                s.stack.pop();
                s.round_end = false;
                let r = s.round as usize;
                let pts = score::goal_points(s, r);
                for p in 0..s.n() as usize {
                    s.players[p].goal_points[r] = pts[p];
                }
                for k in 0..3 {
                    if s.tray[k] != NO_BIRD {
                        s.discard.insert(CardId(s.tray[k]));
                        s.tray[k] = NO_BIRD;
                    }
                }
                s.first = s.first.next(s.n());
                s.round += 1;
                if s.round == 4 {
                    s.over = true;
                    return;
                }
                start_round(s);
                for k in (0..3).rev() {
                    s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k) });
                }
            }
            // A draw with nothing left to draw does nothing.
            Frame::DrawCards { .. } if legal_steps_unchecked(s).is_empty() => {
                s.stack.pop();
            }
            // Chance node with nothing to draw: resolve it here.
            Frame::DrawDeck { .. } if draw_pool(s).is_empty() => {
                s.stack.pop();
            }
            Frame::DrawBonus { .. } if bonus_pool(s).is_empty() => {
                s.stack.pop();
            }
            Frame::Power(pf) => {
                if !power::settle(s, pf) {
                    return;
                }
            }
            // Mandatory discard with an empty hand lapses.
            Frame::EndTurnDiscard { .. } if s.player(s.active).hand.is_empty() => {
                s.stack.pop();
                s.eot_discards = 0;
            }
            _ => return,
        }
    }
}

fn start_round(s: &mut GameState) {
    let cubes = TURNS_PER_ROUND[s.round as usize];
    for p in 0..s.n() as usize {
        s.players[p].cubes = cubes;
        s.players[p].cubes_on = [0; 4]; // removed at round end (§EU-2.1 step 3)
    }
    s.turns_this_round = 0;
    s.active = s.first;
    s.stack.push(Frame::TurnStart);
}

/// Final scores, once `node` is `Terminal`.
pub fn final_scores(s: &GameState) -> [u32; MAX_PLAYERS] {
    score::scores(s)
}
