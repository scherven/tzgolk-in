//! The turn engine: node kinds, legal steps, step and chance application.
//!
//! Public contract (DESIGN.md §3):
//! `new_game` → loop { match `node` { Decision(seat) → pick from `legal_steps`,
//! `apply_step`; Chance → `sample_chance`/`chance_outcomes`, `apply_chance`;
//! Terminal } }. After every application the engine `settle`s: it runs
//! automatic frames until the next decision, chance event, or game end.

use crate::cardset::{BonusSet, CardSet};
use crate::data::powers::Power;
use crate::data::{
    self, bird, BONUS_CARDS, EGG_COST, GOAL_TILES, MAT_BONUS, MAT_GAIN, N_BONUS, OC_CARD_BONUS, OC_EGG_BONUS,
    OC_FOOD_BONUS, OC_MAT_GAIN, OC_RESET,
};
use crate::frame::*;
use crate::hum;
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

const TURNS_PER_ROUND: [u8; 4] = [8, 7, 6, 5];

/// Turns each player takes in round `r`: one more after a "no goal" round,
/// whose cube is kept (RULES-OCEANIA §OC-5.1).
pub fn turns_in_round(s: &GameState, r: usize) -> u8 {
    // One per "no goal" round: the Oceania tile, or a goal a Daurian
    // Jackdaw cached (RULES-PROMOS §PR-3.3; with only one such tile this is
    // the Oceania rule unchanged).
    TURNS_PER_ROUND[r] + s.goals[..r].iter().filter(|&&g| g == data::Goal::NoGoal).count() as u8
}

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
        spent_nectar: [0; 3],
        pink_spent: 0,
        seen: CardSet::EMPTY,
        bonus_seen: BonusSet::EMPTY,
        setup_food: [0; N_FOOD],
        copied: [NO_COPY; 2],
        hum: [NO_HUM; 3],
        track: [0; 5],
        track_max: [0; 5],
        track_side: 0,
        hum_returned: 0,
        hornero: [NO_HORNERO; 3],
        gave_bonus: BonusSet::EMPTY,
        flock_snap: 0,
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
        plan: [0; MAX_PLAYERS],
        held_public: CardSet::EMPTY,
        turn_gained: 0,
        pending_tuck: 0,
        round_end: false,
        pending_nectar: 0,
        tucked_lost: 0,
        bonus_public: BonusSet::EMPTY,
        game_end: false,
        laid_turn: 0,
        fed_turn: 0,
        verditer: 0,
        hum_deck: if cfg.americas() { hum::all_hums() } else { 0 },
        hum_discard: 0,
        hum_limbo: 0,
        hum_tucked: 0,
        garden: [0; 5],
        hum_h: [0; data::N_HUM],
        pending_reset: 0,
        reset_foods: [0; MAX_PLAYERS],
        actor: Seat(0),
        gift: CardSet::EMPTY,
        gift_owner: Seat(0),
        deck_top: [NO_BIRD; 6],
        discard_top: [NO_BIRD; 4],
        shared_bonus: BonusSet::EMPTY,
        pending_cache: 0,
        pending_seed: 0,
        pending_inv: 0,
        pending_bonus: 0,
        pending_upgrade: 0,
        upgrade_card: NO_BIRD,
        upgrade_open: 0,
        last_paid: [0; N_FOOD],
        pred_wins: 0,
        goal_taken: 0,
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
    if cfg.americas() {
        // The garden, each player's grassland hummingbird and track side
        // (RULES-AMERICAS §AM-1.3), after the feeder and before the tray;
        // dealt one at a time so the setup stack stays small.
        s.stack.push(Frame::Hum(hum::HFrame::Setup { k: 0 }));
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
            | Frame::RollOutside { .. }
            | Frame::RollDice { .. }
            | Frame::DrawDiscard { .. }
            | Frame::DrawHum { .. }
            | Frame::PickTrack { .. }
            | Frame::RevealTop
            | Frame::DiscardToPool
            | Frame::BonusDiscardDraw { .. } => Node::Chance,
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
        | Frame::MatReset { p, .. }
        | Frame::EggBonus2 { p, .. }
        | Frame::YellowPick { p, .. }
        | Frame::PlayIgnore { p, .. }
        | Frame::OfferBrown { p, .. } => p,
        Frame::ChooseAction | Frame::EndTurnDiscard { .. } | Frame::AsideKeep { .. } => s.active,
        Frame::Power(pf) => return power::mover(s, &pf),
        Frame::Hum(hf) => return hf.mover(),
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

/// `food_cost` for a bird played from `src`: Small Minivet / Trumpeter
/// Finch may ignore 1 of a named food (RULES-ASIA §AS-5.7, [DECISION] A20:
/// a "/" cost showing that food is then free; [wild] is never ignored).
pub fn food_cost_src(card: CardId, rodent_cards: u8, src: PlaySrc) -> data::Cost {
    if src.free() {
        return data::Cost { food: [0; N_FOOD], wild: 0, either: false, alt: false };
    }
    let mut cost = food_cost(card, rodent_cards);
    if let Some(f) = src.food_ignored() {
        if cost.food[f as usize] > 0 {
            if cost.either {
                cost.food = [0; N_FOOD];
            } else {
                cost.food[f as usize] -= 1;
            }
        }
    }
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

/// The egg cost of column `c` for a bird played from `src` (RULES-CORE
/// §4.2; discounts, RULES-OCEANIA §OC-7.9–7.10).
fn egg_cost(c: usize, src: PlaySrc) -> u8 {
    EGG_COST[c].saturating_sub(src.egg_discount())
}

/// The egg cost of a bird played into `h` of `pl` (its leftmost exposed
/// space), less Rufous Hornero's placeholder eggs on that space
/// (RULES-AMERICAS §AM-6.8).
fn egg_cost_in(pl: &Player, h: Habitat, src: PlaySrc) -> u8 {
    let c = pl.spaces_in(h);
    let base = egg_cost(c, src);
    match pl.hornero_at(h) {
        Some((col, n)) if col == c => base.saturating_sub(n),
        _ => base,
    }
}

/// May a bird from `src` go into `h` of `p` (the habitat, and for "this
/// column" plays the column, §AM-6.9)?
pub fn src_ok(s: &GameState, p: Seat, src: PlaySrc, h: Habitat) -> bool {
    match src {
        PlaySrc::Column(col) => src.allows(h) && s.player(p).spaces_in(h) == col as usize,
        _ => src.allows(h),
    }
}

/// Can `p` pay `card`'s food cost now (RULES-CORE §4.3)?
fn can_pay_food(s: &GameState, p: Seat, card: CardId, src: PlaySrc) -> bool {
    can_pay_food_in(s, p, card, src, &mut PlayCtx::default())
}

/// What playability checks of one player's cards share, computed on first
/// use (`eff_food`, `ptarmigan_wild` and `total_eggs` depend only on the
/// state and the player).
#[derive(Default)]
pub(crate) struct PlayCtx {
    food: Option<([u8; N_FOOD], u8)>,
    eggs: Option<u32>,
    /// `room` answers per habitat for one source.
    room: Option<(PlaySrc, [Option<bool>; 3])>,
}

impl PlayCtx {
    fn food(&mut self, s: &GameState, p: Seat) -> ([u8; N_FOOD], u8) {
        *self.food.get_or_insert_with(|| (power::eff_food(s, p), power::ptarmigan_wild(s, p)))
    }
    fn eggs(&mut self, pl: &Player) -> u32 {
        *self.eggs.get_or_insert_with(|| pl.total_eggs())
    }
    /// Is there an empty space in `h` that a bird from `src` may take,
    /// with its egg cost paid? (The card-independent part of `playable`.)
    fn room(&mut self, s: &GameState, p: Seat, src: PlaySrc, h: Habitat) -> bool {
        if !matches!(self.room, Some((x, _)) if x == src) {
            self.room = Some((src, [None; 3]));
        }
        if let Some((_, r)) = &self.room {
            if let Some(v) = r[h as usize] {
                return v;
            }
        }
        let pl = s.player(p);
        let v = src_ok(s, p, src, h) && pl.spaces_in(h) < ROW_LEN && self.eggs(pl) >= egg_cost_in(pl, h, src) as u32;
        if let Some((_, r)) = &mut self.room {
            r[h as usize] = Some(v);
        }
        v
    }
}

/// `can_pay_food` sharing `ctx` across calls for the same `s` and `p`.
fn can_pay_food_in(s: &GameState, p: Seat, card: CardId, src: PlaySrc, ctx: &mut PlayCtx) -> bool {
    if src.free() {
        return true;
    }
    let (eff, wild) = ctx.food(s, p);
    pay::can_pay_w(&food_cost_src(card, max_rodent_cards(s, p, card), src), &eff, s.cfg.food_mask(), wild)
}

/// Can `p` play `card` into `h` right now, paying its costs (RULES-CORE §4.3)?
pub fn can_play_into(s: &GameState, p: Seat, card: CardId, h: Habitat) -> bool {
    can_play_into_src(s, p, card, h, PlaySrc::Action)
}

/// `can_play_into` with `src`'s egg-cost discount.
pub fn can_play_into_src(s: &GameState, p: Seat, card: CardId, h: Habitat, src: PlaySrc) -> bool {
    if let PlaySrc::Ignore(x, f) = src {
        // Either discount (§AS-5.7).
        return can_play_into_src(s, p, card, h, PlaySrc::ExtraDisc(x, 1))
            || can_play_into_src(s, p, card, h, PlaySrc::ExtraFood(x, f));
    }
    let pl = s.player(p);
    let b = bird(card);
    if !b.lives_in(h) {
        return false;
    }
    let c = pl.spaces_in(h);
    c < ROW_LEN && src_ok(s, p, src, h) && pl.total_eggs() >= egg_cost_in(pl, h, src) as u32 && can_pay_food(s, p, card, src)
}

/// Can `card` replace one of `p`'s birds in `h`, paying its food cost but no
/// egg cost (Southern Cassowary, RULES-OCEANIA §OC-7.9)?
fn can_replace(s: &GameState, p: Seat, card: CardId, h: Habitat, src: PlaySrc) -> bool {
    h == Habitat::Forest
        && bird(card).lives_in(h)
        && s.player(p).birds_in(h) > 0
        && power::power_of(card) == Power::ReplaceForest
        && can_pay_food(s, p, card, replace_src(src))
}

/// The source a replacing bird pays under: the play's own (a free drawn
/// bird pays nothing, §PR-2.1), with "ignore 1 [food] or 1 egg" taken as
/// the food, since a replacement has no egg cost (§OC-7.9, §AS-5.7). (No
/// printed pair makes the food matter today: Small Minivet ignores [inv],
/// which Southern Cassowary's cost does not show.)
fn replace_src(src: PlaySrc) -> PlaySrc {
    match src {
        PlaySrc::Ignore(x, f) => PlaySrc::ExtraFood(x, f),
        other => other,
    }
}

/// Can `card` be played on top of one of `p`'s birds in `h` (Common Buzzard
/// family, §EU-7.1)? It must be able to live there.
fn can_play_on_top(s: &GameState, p: Seat, card: CardId, h: Habitat) -> bool {
    let b = bird(card);
    b.cost.alt && b.lives_in(h) && s.player(p).birds_in(h) > 0 && power::power_of(card) == Power::PlayOnTop
}

fn src_allows(src: PlaySrc, h: Habitat) -> bool {
    // A "this column" play needs an empty space: not on top of a bird or in
    // its place (§AM-6.9); `can_play_into_src` checks the column.
    src.allows(h) && !matches!(src, PlaySrc::Column(_))
}

/// Can `p` play `card` from `src` at all? Same answer as trying
/// `can_play_into` / `can_play_on_top` for every allowed habitat, but the
/// habitat-independent checks (eggs, food) run once.
pub fn playable(s: &GameState, p: Seat, card: CardId, src: PlaySrc) -> bool {
    playable_in(s, p, card, src, &mut PlayCtx::default())
}

/// `playable` sharing `ctx` across calls for the same `s` and `p`.
pub(crate) fn playable_in(s: &GameState, p: Seat, card: CardId, src: PlaySrc, ctx: &mut PlayCtx) -> bool {
    if let PlaySrc::Ignore(x, f) = src {
        // Either discount (§AS-5.7).
        return playable_in(s, p, card, PlaySrc::ExtraDisc(x, 1), ctx) || playable_in(s, p, card, PlaySrc::ExtraFood(x, f), ctx);
    }
    let b = bird(card);
    if b.cost.alt && HABITATS.iter().any(|&h| src_allows(src, h) && can_play_on_top(s, p, card, h)) {
        return true;
    }
    let pl = s.player(p);
    let room = HABITATS.iter().any(|&h| b.lives_in(h) && ctx.room(s, p, src, h));
    let replace = !room && src_allows(src, Habitat::Forest) && b.lives_in(Habitat::Forest) && pl.birds_in(Habitat::Forest) > 0
        && power::power_of(card) == Power::ReplaceForest;
    (room || replace) && can_pay_food_in(s, p, card, src, ctx)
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

/// The active player paid for a mat upgrade (California Scrub-Jay,
/// RULES-PROMOS §PR-4.2): bit 0-5 a food, 6 an egg, 7 a card (`card`).
fn upgraded(s: &mut GameState, bit: u8, card: u16) {
    if s.cfg.has_set(data::Set::PromoUs) && !s.round_end {
        s.pending_upgrade |= 1 << bit;
        if bit == 7 {
            s.upgrade_card = card;
        }
    }
}

fn discard_from_hand(s: &mut GameState, p: Seat, c: CardId) {
    let pl = s.player_mut(p);
    debug_assert!(pl.hand.contains(c));
    pl.hand.remove(c);
    pl.hand_public.remove(c);
    s.discard_push(c);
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
        s.discard_top = [NO_BIRD; 4];
    }
    assert!(s.deck.contains(c), "drawn card not in deck");
    s.deck.remove(c);
    // A known top card is drawn first (RULES-PROMOS §PR-2.2).
    if let Some(i) = s.deck_top.iter().position(|&t| t == c.0) {
        s.deck_top.copy_within(i + 1.., i);
        let n = s.deck_top.len();
        s.deck_top[n - 1] = NO_BIRD;
    }
    if s.deck.is_empty() {
        s.deck = s.discard;
        s.discard = CardSet::EMPTY;
        s.discard_top = [NO_BIRD; 4];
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

/// The cards a `PlayPick` chooses from.
fn play_pick_pool(s: &GameState, p: Seat, src: PlaySrc) -> CardSet {
    match src {
        PlaySrc::Tray => s.tray_cards().fold(CardSet::EMPTY, |mut m, c| {
            m.insert(c);
            m
        }),
        PlaySrc::Drawn(..) => s.drawn,
        _ => s.player(p).hand,
    }
}

/// True only if the decision on top surely has 2 or more legal steps, so
/// `settle` need not list them (false: unknown, list them).
fn surely_not_forced(s: &GameState) -> bool {
    match s.stack.top() {
        // GainFood, LayEggs and DrawCards are always offered.
        Some(Frame::ChooseAction) | Some(Frame::OfferBrown { .. }) | Some(Frame::PlayIgnore { .. }) => true,
        Some(&Frame::PlayPick { p, src }) => {
            // Stop follows any playable card unless the play was paid for
            // (see `legal_steps_unchecked`): then 2 playable cards are needed.
            let need = if src.optional() && !matches!(src, PlaySrc::Paid(..)) { 1 } else { 2 };
            let mut n = 0;
            let mut ctx = PlayCtx::default();
            for c in play_pick_pool(s, p, src).iter() {
                if playable_in(s, p, c, src, &mut ctx) {
                    n += 1;
                    if n >= need {
                        return true;
                    }
                }
            }
            false
        }
        _ => false,
    }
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
            let mut ctx = PlayCtx::default();
            for c in s.player(s.active).hand.iter() {
                if playable_in(s, s.active, c, PlaySrc::Action, &mut ctx) {
                    out.push(Step::Card(c));
                }
            }
            out.push(Step::Action(ActionKind::GainFood as u8));
            out.push(Step::Action(ActionKind::LayEggs as u8));
            out.push(Step::Action(ActionKind::DrawCards as u8));
        }
        Frame::PlayPick { p, src } => {
            let mut ctx = PlayCtx::default();
            for c in play_pick_pool(s, p, src).iter() {
                if playable_in(s, p, c, src, &mut ctx) {
                    out.push(Step::Card(c));
                }
            }
            // After paying for the play, Stop only when nothing can be played.
            if src.optional() && !(matches!(src, PlaySrc::Paid(..)) && !out.is_empty()) {
                out.push(Step::Stop);
            }
        }
        Frame::PlayHabitat { p, card, src } => {
            for h in HABITATS {
                if src_ok(s, p, src, h) && can_play_into_src(s, p, CardId(card), h, src) {
                    out.push(Step::Habitat(h));
                }
            }
            // In place of a forest bird, without the egg cost (§OC-7.9).
            if src_allows(src, Habitat::Forest) && can_replace(s, p, CardId(card), Habitat::Forest, src) {
                for c in 0..s.player(p).birds_in(Habitat::Forest) {
                    out.push(Step::Slot(Habitat::Forest, c as u8));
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
        Frame::PlayCards { p, card, used, min_id, src, .. } => {
            let card = CardId(card);
            let rodents = bird(card).cost.food[Food::Rodent as usize];
            let eff = power::eff_food(s, p);
            // Rock Ptarmigan's tokens count, as in `can_pay_food` and
            // `PlayFood` (RULES-PROMOS §PR-2.6).
            let wild = power::ptarmigan_wild(s, p);
            let others: SmallVec<[CardId; 16]> =
                s.player(p).hand.iter().filter(|&c| c != card && c.0 >= min_id).collect();
            if used < rodents {
                for (i, &c) in others.iter().enumerate() {
                    // Paying with c must leave a completable payment: the most
                    // cards that could still follow, then the food.
                    let more = ((others.len() - i - 1) as u8).min(rodents - used - 1);
                    if pay::can_pay_w(&food_cost_src(card, used + 1 + more, src), &eff, s.cfg.food_mask(), wild) {
                        out.push(Step::Card(c));
                    }
                }
            }
            if pay::can_pay_w(&food_cost_src(card, used, src), &eff, s.cfg.food_mask(), wild) {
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
        Frame::PlayFood { p, card, paid, min, rodent_cards, src, .. } => {
            let mut orig = power::eff_food(s, p);
            for i in 0..N_FOOD {
                orig[i] += paid[i];
            }
            let pays = pay::payments_w(&food_cost_src(CardId(card), rodent_cards, src), &orig, s.cfg.food_mask(), power::ptarmigan_wild(s, p));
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
                // A dual face gives either of its foods (one step each).
                let (a, b) = face.foods();
                out.push(Step::Die(face, a));
                if let Some(b) = b {
                    out.push(Step::Die(face, b));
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
                // Oceania mat: 1 [nectar] instead of the egg (§OC-3.1).
                if s.cfg.oceania() && pl.food[Food::Nectar as usize] > 0 {
                    out.push(Step::Food(Food::Nectar));
                }
            }
            out.push(Step::Stop);
        }
        Frame::MatReset { p, row } => {
            // Paying to reset a uniform feeder is dominated (the free reset
            // of §6.3 comes before the first die), and so is resetting the
            // tray with no card left to refill it.
            let useful = match row {
                Habitat::Forest => !s.feeder_uniform(),
                _ => !draw_pool(s).is_empty(),
            };
            if useful {
                for &f in s.cfg.foods() {
                    if power::avail(s, p, f) > 0 {
                        out.push(Step::Food(f));
                    }
                }
            }
            out.push(Step::Stop);
        }
        Frame::EggBonus2 { p, min_slot, min_pay, .. } => {
            let pl = s.player(p);
            let room = (min_slot..15).any(|i| {
                let (h, c) = slot_of(i);
                c < pl.birds_in(h) && pl.slot(h, c).eggs < bird(CardId(pl.slot(h, c).bird)).egg_limit
            });
            if room {
                for &f in s.cfg.foods() {
                    if f as u16 >= min_pay && power::avail(s, p, f) > 0 {
                        out.push(Step::Food(f));
                    }
                }
                for c in pl.hand.iter() {
                    if 6 + c.0 >= min_pay {
                        out.push(Step::Card(c));
                    }
                }
            }
            out.push(Step::Stop);
        }
        Frame::YellowPick { p, done } => {
            for (h, c, _) in s.player(p).birds() {
                let i = slot_index(h, c);
                if done >> i & 1 == 0 && power::yellow_usable(s, p, h, c) {
                    out.push(Step::Slot(h, c as u8));
                }
            }
            if !out.is_empty() {
                out.push(Step::Stop);
            }
        }
        Frame::OfferBrown { .. } | Frame::PlayIgnore { .. } => {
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
        Frame::Hum(hf) => hum::legal(s, &hf, &mut out),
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
    if s.cfg.reset_pinks() {
        // Who would reroll the feeder now (pinks on resets, §AM-6.10).
        if let Some(Node::Decision(m)) = s.stack.top().map(|_| node(s)) {
            s.actor = m;
        }
    }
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
            // From the tray or the drawn cards: into the hand first (§PR-2.1).
            match src {
                PlaySrc::Tray => {
                    let k = s.tray.iter().position(|&b| b == c.0).expect("tray card");
                    s.tray[k] = NO_BIRD;
                    s.player_mut(p).hand.insert(c);
                }
                PlaySrc::Drawn(..) => {
                    s.drawn.remove(c);
                    s.held_public.remove(c);
                    s.player_mut(p).hand.insert(c);
                }
                _ => {}
            }
            // Choosing a bird to play reveals it (it is on its way to the mat).
            s.player_mut(p).hand_public.insert(c);
            match src {
                PlaySrc::Extra(h)
                | PlaySrc::ExtraDisc(h, _)
                | PlaySrc::Paid(h, _)
                | PlaySrc::Ignore(h, _)
                | PlaySrc::ExtraFood(h, _)
                    if !can_play_on_top(s, p, c, h) && !can_replace(s, p, c, h, src) =>
                {
                    begin_payment(s, p, c, h, src)
                }
                _ => s.stack.push(Frame::PlayHabitat { p, card: c.0, src }),
            }
        }
        (Frame::PlayPick { .. }, Step::Stop) => {}
        (Frame::PlayHabitat { p, card, src }, Step::Habitat(h)) => begin_payment(s, p, CardId(card), h, src),
        (Frame::PlayHabitat { p, card, src }, Step::Slot(h, c)) => {
            if power::power_of(CardId(card)) == Power::ReplaceForest {
                // Pay the food cost only, then replace (§OC-7.9).
                let src = replace_src(src);
                s.stack.push(Frame::PlaceReplace { p, card, h, c, src });
                // A free play (a game-end power's drawn bird, §PR-2.1) pays nothing.
                if !food_cost_src(CardId(card), 0, src).is_free() {
                    s.stack.push(Frame::PlayFood { p, card, h, paid: [0; N_FOOD], min: 0, src, rodent_cards: 0 });
                }
            } else {
                s.stack.push(Frame::PlaceOnTop { p, card, h, c, src });
            }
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
                s.know_only(c, 1 << p.0);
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
            power::spend_for_bird(s, p, fd, h); // nectar to the played row's spent space (§OC-2.3)
            paid[fi] += 1;
            s.last_paid[fi] += 1;
            let mut orig = power::eff_food(s, p);
            for i in 0..N_FOOD {
                orig[i] += paid[i];
            }
            let pays = pay::payments_w(&food_cost_src(CardId(card), rodent_cards, src), &orig, s.cfg.food_mask(), power::ptarmigan_wild(s, p));
            if !pays.contains(&paid) {
                s.stack.push(Frame::PlayFood { p, card, h, paid, min: fi as u8, src, rodent_cards });
            }
        }
        (Frame::TakeDice { p, left, action, stop }, Step::Die(face, fd)) => {
            s.feeder[face as usize] -= 1;
            power::gain(s, p, fd, 1);
            power::fed(s, p, fd);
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
            upgraded(s, 7, c.0);
            s.stack.push(Frame::TakeDice { p, left: 1, action: true, stop: false });
        }
        (Frame::FoodBonus { .. }, Step::Stop) => {}
        (Frame::LayEggs { p, left, stop, .. }, Step::Slot(h, c)) => {
            power::add_egg(s, p, h, c as usize, 1);
            let here = slot_index(h, c as usize);
            if left > 1 {
                s.stack.push(Frame::LayEggs { p, left: left - 1, min_slot: here, stop });
            } else if let Some(Frame::EggBonus { min_slot, .. } | Frame::EggBonus2 { min_slot, .. }) = s.stack.top_mut() {
                *min_slot = here; // the bonus egg continues the canonical order
            }
        }
        (Frame::LayEggs { .. }, Step::Stop) => {
            // Stopping early, then paying food for an egg: strictly worse.
            if matches!(s.stack.top(), Some(Frame::EggBonus { .. } | Frame::EggBonus2 { .. })) {
                s.stack.pop();
            }
        }
        (Frame::EggBonus { p, min_slot }, Step::Food(fd)) => {
            power::spend(s, p, fd, Habitat::Grassland);
            upgraded(s, fd as u8, NO_BIRD);
            s.stack.push(Frame::LayEggs { p, left: 1, min_slot, stop: false });
        }
        (Frame::EggBonus { .. }, Step::Stop) => {}
        (Frame::EggBonus2 { p, min_slot, left, .. }, st) if st != Step::Stop => {
            let key = match st {
                Step::Food(f) => {
                    power::spend(s, p, f, Habitat::Grassland);
                    upgraded(s, f as u8, NO_BIRD);
                    f as u16
                }
                Step::Card(c) => {
                    discard_from_hand(s, p, c);
                    upgraded(s, 7, c.0);
                    6 + c.0
                }
                _ => unreachable!(),
            };
            if left > 1 {
                s.stack.push(Frame::EggBonus2 { p, min_slot, left: left - 1, min_pay: key });
            }
            s.stack.push(Frame::LayEggs { p, left: 1, min_slot, stop: false });
        }
        (Frame::EggBonus2 { .. }, Step::Stop) => {}
        (Frame::MatReset { p, row }, Step::Food(f)) => {
            power::spend(s, p, f, row);
            upgraded(s, f as u8, NO_BIRD);
            if row == Habitat::Forest {
                s.stack.push(Frame::RollFeeder);
            } else {
                for k in 0..3 {
                    if s.tray[k] != NO_BIRD {
                        s.discard_push(CardId(s.tray[k]));
                        s.tray[k] = NO_BIRD;
                    }
                }
                for k in (0..3).rev() {
                    s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k) });
                }
            }
        }
        (Frame::MatReset { .. }, Step::Stop) => {}
        (Frame::YellowPick { p, done }, Step::Slot(h, c)) => {
            s.stack.push(Frame::YellowPick { p, done: done | 1 << slot_index(h, c as usize) });
            power::push_yellow(s, p, h, c as usize);
        }
        (Frame::YellowPick { .. }, Step::Stop) => {}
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
            upgraded(s, 6, NO_BIRD);
            s.stack.push(Frame::DrawCards { p, left: 1, min_id: 0, eot: false, stop: false, to: DrawTo::Hand });
        }
        (Frame::CardBonus { p }, Step::Food(f)) => {
            power::spend(s, p, f, Habitat::Wetland);
            upgraded(s, f as u8, NO_BIRD);
            s.stack.push(Frame::DrawCards { p, left: 1, min_id: 0, eot: false, stop: false, to: DrawTo::Hand });
        }
        (Frame::CardBonus { .. }, Step::Stop) => {}
        (Frame::OfferBrown { p, h, col }, Step::Yes) => power::push_brown_cube(s, p, h, col as usize),
        (Frame::PlayIgnore { p, card, h, .. }, Step::Yes) => begin_payment(s, p, CardId(card), h, PlaySrc::ExtraDisc(h, 1)),
        (Frame::PlayIgnore { p, card, h, food }, Step::No) => {
            begin_payment(s, p, CardId(card), h, PlaySrc::ExtraFood(h, food))
        }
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
        (Frame::Hum(hf), st) => hum::apply(s, hf, st),
        (f, st) => panic!("step {st:?} does not apply to {f:?}"),
    }
}

fn start_action(s: &mut GameState, p: Seat, a: ActionKind) {
    // The hummingbird action that ends a row action (RULES-AMERICAS §AM-2.2):
    // after the row's brown powers, before the end of the turn.
    if s.cfg.americas() {
        let row = match a {
            ActionKind::PlayBird => None,
            ActionKind::GainFood => Some(Habitat::Forest),
            ActionKind::LayEggs => Some(Habitat::Grassland),
            ActionKind::DrawCards => Some(Habitat::Wetland),
        };
        if let Some(h) = row {
            s.stack.push(Frame::Hum(hum::HFrame::RowAction { p, h }));
        }
    }
    if s.cfg.oceania() {
        return start_action_oceania(s, p, a);
    }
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

/// The basic actions on the Oceania player mat (RULES-OCEANIA §OC-3): the
/// optional reset, the gain, then the bonus conversion(s), in printed order.
fn start_action_oceania(s: &mut GameState, p: Seat, a: ActionKind) {
    let pl = s.player(p);
    match a {
        ActionKind::PlayBird => s.stack.push(Frame::PlayPick { p, src: PlaySrc::Action }),
        ActionKind::GainFood => {
            let c = pl.spaces_in(Habitat::Forest);
            s.action_rodent = false;
            s.stack.push(Frame::ActivateRow { p, h: Habitat::Forest, col: c as i8 - 1 });
            s.stack.push(Frame::PinkAfterAction { action: a });
            if OC_FOOD_BONUS[c] {
                s.stack.push(Frame::FoodBonus { p });
            }
            s.stack.push(Frame::TakeDice { p, left: OC_MAT_GAIN[c], action: true, stop: true });
            if OC_RESET[c] {
                s.stack.push(Frame::MatReset { p, row: Habitat::Forest });
            }
        }
        ActionKind::LayEggs => {
            let c = pl.spaces_in(Habitat::Grassland);
            s.stack.push(Frame::ActivateRow { p, h: Habitat::Grassland, col: c as i8 - 1 });
            s.stack.push(Frame::PinkAfterAction { action: a });
            if OC_EGG_BONUS[c] > 0 {
                s.stack.push(Frame::EggBonus2 { p, min_slot: 0, left: OC_EGG_BONUS[c], min_pay: 0 });
            }
            s.stack.push(Frame::LayEggs { p, left: OC_MAT_GAIN[c], min_slot: 0, stop: true });
        }
        ActionKind::DrawCards => {
            let c = pl.spaces_in(Habitat::Wetland);
            s.stack.push(Frame::ActivateRow { p, h: Habitat::Wetland, col: c as i8 - 1 });
            s.stack.push(Frame::PinkAfterAction { action: a });
            if OC_CARD_BONUS[c] {
                s.stack.push(Frame::CardBonus { p });
            }
            s.stack.push(Frame::DrawCards { p, left: OC_MAT_GAIN[c], min_id: 0, eot: false, stop: true, to: DrawTo::Hand });
            if OC_RESET[c] {
                s.stack.push(Frame::MatReset { p, row: Habitat::Wetland });
            }
        }
    }
}

/// After choosing the bird and habitat: eggs, then cards for [rodent]
/// (§EU-7.2), then food, then placement.
fn begin_payment(s: &mut GameState, p: Seat, card: CardId, h: Habitat, src: PlaySrc) {
    if let PlaySrc::Ignore(x, f) = src {
        // Which part of the cost to ignore (§AS-5.7): ask only when both
        // are possible and both change something.
        let c = s.player(p).spaces_in(h);
        let egg = EGG_COST[c] > 0 && can_play_into_src(s, p, card, h, PlaySrc::ExtraDisc(x, 1));
        let fd = bird(card).cost.food[f as usize] > 0 && can_play_into_src(s, p, card, h, PlaySrc::ExtraFood(x, f));
        match (egg, fd) {
            (true, true) => s.stack.push(Frame::PlayIgnore { p, card: card.0, h, food: f }),
            (true, false) => begin_payment(s, p, card, h, PlaySrc::ExtraDisc(x, 1)),
            (false, true) => begin_payment(s, p, card, h, PlaySrc::ExtraFood(x, f)),
            (false, false) => begin_payment(s, p, card, h, PlaySrc::Extra(x)),
        }
        return;
    }
    let eggs = egg_cost_in(s.player(p), h, src);
    s.last_paid = [0; N_FOOD];
    s.stack.push(Frame::PlaceBird { p, card: card.0, h, src, tuck: 0 });
    // Great Spotted Kiwi's [inv] pays only while it holds an egg: with the
    // NZ pack the food is paid before the eggs (one payment, §PR-2.6).
    let cards = !src.free() && max_rodent_cards(s, p, card) > 0;
    let food_first = s.cfg.has_set(data::Set::PromoNz);
    if food_first && eggs > 0 {
        s.stack.push(Frame::PlayEggs { p, card: card.0, h, left: eggs, min_slot: 0, src });
    }
    if cards {
        s.stack.push(Frame::PlayCards { p, card: card.0, h, used: 0, min_id: 0, src });
    } else if !food_cost_src(card, 0, src).is_free() {
        s.stack.push(Frame::PlayFood { p, card: card.0, h, paid: [0; N_FOOD], min: 0, src, rodent_cards: 0 });
    }
    if !food_first && eggs > 0 {
        s.stack.push(Frame::PlayEggs { p, card: card.0, h, left: eggs, min_slot: 0, src });
    }
}

/// The [rodent] paid with cards are settled: record the tucks on the pending
/// placement and pay the rest of the cost in food.
fn finish_card_payment(s: &mut GameState, p: Seat, card: CardId, h: Habitat, used: u8, src: PlaySrc) {
    // The placement is on top, or under the egg payment (NZ pack, §PR-2.6).
    if let Some(Frame::PlaceBird { tuck, .. }) =
        s.stack.iter_mut_from_top().take(2).find(|f| matches!(f, Frame::PlaceBird { .. }))
    {
        *tuck = used;
    }
    if !food_cost_src(card, used, src).is_free() {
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
        Frame::RollFeeder => dice_distribution_for(5, s.cfg.die_faces()),
        Frame::DrawDiscard { .. } | Frame::RevealTop | Frame::DiscardToPool => {
            if s.discard.is_empty() {
                return vec![(Outcome::Nothing, 1.0)];
            }
            let p = 1.0 / s.discard.len() as f64;
            s.discard.iter().map(|c| (Outcome::Card(c), p)).collect()
        }
        Frame::BonusDiscardDraw { .. } => {
            if s.bonus_discard.is_empty() {
                return vec![(Outcome::Nothing, 1.0)];
            }
            let p = 1.0 / s.bonus_discard.len() as f64;
            s.bonus_discard.iter().map(|b| (Outcome::Bonus(b), p)).collect()
        }
        Frame::DrawDeck { .. } if s.deck_top[0] != NO_BIRD => vec![(Outcome::Card(CardId(s.deck_top[0])), 1.0)],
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
        Frame::RollOutside { food, effect: OutsideEffect::CacheEach, .. } => {
            // How many of n dice show the food: binomial(n, k/6), k faces.
            let n = 5 - s.feeder_count() as i32;
            let k6 = faces_showing(s, food) as f64;
            let choose = |k: i32| (1..=k).fold(1.0f64, |a, i| a * (n - k + i) as f64 / i as f64);
            (0..=n)
                .map(|k| (Outcome::Count(k as u8), choose(k) * (k6 / 6.0).powi(k) * ((6.0 - k6) / 6.0).powi(n - k)))
                .collect()
        }
        Frame::RollDice { n, mask, use_, .. } => power::roll_distribution(s, n, mask, use_),
        Frame::DrawHum { .. } => hum::draw_outcomes(s),
        Frame::PickTrack { .. } => hum::track_outcomes(),
        Frame::RollOutside { food, .. } => {
            // Any of n dice (also GainCache) showing the food: 1 - ((6-k)/6)^n, k faces (§5.13).
            let n = 5 - s.feeder_count();
            let k6 = faces_showing(s, food) as f64;
            let hit = 1.0 - ((6.0 - k6) / 6.0).powi(n as i32);
            vec![(Outcome::Flag(true), hit), (Outcome::Flag(false), 1.0 - hit)]
        }
        f => panic!("chance_outcomes on {f:?}"),
    }
}

/// How many faces of one die can show `food` when rolled outside the feeder
/// (dice predators name fish or rodent: 1 face on core and Oceania dice).
fn faces_showing(s: &GameState, food: Food) -> u32 {
    s.cfg.die_faces().iter().filter(|f| f.gives(food)).count() as u32
}

/// All face-count vectors for `n` fair core dice, with multinomial probabilities.
pub fn dice_distribution(n: u8) -> Vec<(Outcome, f64)> {
    dice_distribution_for(n, &CORE_DIE)
}

/// All face-count vectors for `n` fair dice with the given 6 faces.
pub fn dice_distribution_for(n: u8, faces: &[Face; 6]) -> Vec<(Outcome, f64)> {
    let mut out = Vec::new();
    let mut counts = [0u8; 6];
    fn fact(k: u8) -> f64 {
        (1..=k as u64).product::<u64>() as f64
    }
    fn rec(i: usize, left: u8, n: u8, counts: &mut [u8; 6], faces: &[Face; 6], out: &mut Vec<(Outcome, f64)>) {
        if i == 5 {
            counts[i] = left;
            let mut ways = fact(n);
            let mut d = [0u8; N_FACES];
            for (j, &k) in counts.iter().enumerate() {
                ways /= fact(k);
                d[faces[j] as usize] = k;
            }
            out.push((Outcome::Dice(d), ways / 6f64.powi(n as i32)));
            return;
        }
        for k in 0..=left {
            counts[i] = k;
            rec(i + 1, left - k, n, counts, faces, out);
        }
    }
    rec(0, n, n, &mut counts, faces, &mut out);
    out
}

pub fn sample_chance<R: Rng>(s: &GameState, rng: &mut R) -> Outcome {
    match *s.stack.top().expect("no frame") {
        Frame::RollOutside { food, effect: OutsideEffect::CacheEach, .. } => {
            let n = 5 - s.feeder_count();
            let k = faces_showing(s, food);
            Outcome::Count((0..n).filter(|_| rng.gen_range(0..6) < k).count() as u8)
        }
        Frame::RollOutside { food, .. } => {
            let n = 5 - s.feeder_count();
            let k = faces_showing(s, food);
            let hit = (0..n).any(|_| rng.gen_range(0..6) < k);
            Outcome::Flag(hit)
        }
        Frame::RollDice { n, mask, use_, .. } => power::roll_sample(s, n, mask, use_, rng),
        Frame::RollFeeder => {
            let faces = s.cfg.die_faces();
            let mut counts = [0u8; N_FACES];
            for _ in 0..5 {
                counts[faces[rng.gen_range(0..6)] as usize] += 1;
            }
            Outcome::Dice(counts)
        }
        Frame::DrawDiscard { .. } | Frame::RevealTop | Frame::DiscardToPool => {
            if s.discard.is_empty() {
                Outcome::Nothing
            } else {
                Outcome::Card(s.discard.nth(rng.gen_range(0..s.discard.len())))
            }
        }
        Frame::BonusDiscardDraw { .. } => {
            if s.bonus_discard.is_empty() {
                Outcome::Nothing
            } else {
                Outcome::Bonus(s.bonus_discard.nth(rng.gen_range(0..s.bonus_discard.len())))
            }
        }
        Frame::DrawDeck { .. } if s.deck_top[0] != NO_BIRD => Outcome::Card(CardId(s.deck_top[0])),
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
        Frame::DrawHum { .. } => {
            // `hum::draw_outcomes` walked as below, without the list.
            let pool = hum::hum_pool(s);
            let mut x: f64 = rng.gen();
            if pool == 0 {
                return Outcome::Nothing;
            }
            let p = 1.0 / pool.count_ones() as f64;
            let mut last = 0;
            for i in 0..data::N_HUM as u8 {
                if pool >> i & 1 == 1 {
                    if x < p {
                        return Outcome::Hum(i);
                    }
                    x -= p;
                    last = i;
                }
            }
            Outcome::Hum(last)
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
            if s.cfg.reset_pinks() && !s.round_end {
                // "Another player resets the birdfeeder" pinks: who rerolled,
                // and the foods it showed right then (§AM-6.10).
                let a = s.actor;
                let mut shown = 0u8;
                for face in FACES {
                    if d[face as usize] > 0 {
                        let (x, y) = face.foods();
                        shown |= 1 << x as u8;
                        if let Some(y) = y {
                            shown |= 1 << y as u8;
                        }
                    }
                }
                s.pending_reset |= 1 << a.0;
                s.reset_foods[a.idx()] |= shown;
            }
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
                        s.discard_push(c);
                    }
                }
                DrawDest::Pool => s.limbo.insert(c),
                DrawDest::HuntX { p, slot, test, cache } => {
                    // Revealed to all (Q8); star wingspans are wild (§OC-1.6).
                    if power::hunt_pass(c, test) {
                        let (h, col) = power::slot_of(slot);
                        let sl = s.player_mut(p).slot_mut(h, col);
                        sl.tucked += 1;
                        if let Some(f) = cache {
                            sl.cached[f as usize] += 1;
                            power::note_cache(s, p);
                        }
                        s.tucked.insert(c);
                        s.tucked_public.insert(c);
                        power::predator_succeeded_by(s, p);
                        power::tucked_by(s, p);
                    } else {
                        s.discard_push(c);
                    }
                }
                DrawDest::Owl { p, .. } => {
                    // Revealed (§AS-3.3, [DECISION] A4) and held for the check.
                    s.drawn.insert(c);
                    s.held_public.insert(c);
                    debug_assert_eq!(s.drawn_owner, p);
                }
                DrawDest::KeepIf { p, test } => {
                    // Revealed to prove the condition (B:Plumbeous Redstart 20221207).
                    if power::hunt_pass(c, test) {
                        let pl = s.player_mut(p);
                        pl.hand.insert(c);
                        pl.hand_public.insert(c);
                    } else {
                        s.discard_push(c);
                    }
                }
                DrawDest::CostSort { p, slot, mask, tuck_match } => {
                    // Revealed to everyone (as hunted cards, Q8; RULES-AMERICAS
                    // §AM-6.3); [wild] does not count.
                    let shown = (0..5u8).filter(|&f| mask >> f & 1 == 1 && bird(c).cost.food[f as usize] > 0).fold(0u8, |m, f| m | 1 << f);
                    if (shown != 0) == tuck_match {
                        let (h, col) = power::slot_of(slot);
                        s.player_mut(p).slot_mut(h, col).tucked += 1;
                        s.tucked.insert(c);
                        s.tucked_public.insert(c);
                        power::tucked_by(s, p);
                    } else {
                        s.discard_push(c);
                        // Hooded Siskin: 1 [seed]; Blue-Headed Parrot: 1 of the
                        // foods shown, chosen when both show (B:Blue-Headed Parrot 20260305).
                        let gain = if shown != 0 { shown } else { mask };
                        if gain.count_ones() == 1 {
                            power::gain(s, p, Food::from_index(gain.trailing_zeros() as usize), 1);
                        } else {
                            s.stack.push(Frame::Power(power::PFrame::GainChoice { p, left: 1, mask: gain, min: 0 }));
                        }
                    }
                }
                DrawDest::Reveal { p, slot, kind } => power::promos::reveal(s, p, slot, kind, c),
                DrawDest::Penguin { p, slot } => {
                    // Discarded face up; 1 [fish] per [fish] icon ("/" costs: 1).
                    s.discard_push(c);
                    let fish = bird(c).cost.food[Food::Fish as usize];
                    if fish > 0 {
                        let (h, col) = power::slot_of(slot);
                        power::add_cache(s, p, h, col, Food::Fish, fish);
                    }
                }
            }
        }
        (Frame::RevealTop, Outcome::Card(c)) => {
            // The top card of the shuffled pile is now known (§PR-2.4).
            s.discard_top.copy_within(0..3, 1);
            s.discard_top[0] = c.0;
        }
        (Frame::DiscardToPool, Outcome::Card(c)) => {
            s.discard.remove(c);
            s.limbo.insert(c);
        }
        (Frame::BonusDiscardDraw { .. }, Outcome::Bonus(b)) => {
            // Everyone knows the bonus discard pile (Q9): shown to all.
            s.bonus_discard.remove(b);
            s.bonus_limbo.insert(b);
            for q in 0..s.n() as usize {
                s.players[q].bonus_seen.insert(b);
            }
        }
        (Frame::RevealTop | Frame::DiscardToPool | Frame::BonusDiscardDraw { .. }, Outcome::Nothing) => {}
        (Frame::DrawDiscard { p: _ }, Outcome::Card(c)) => {
            // Everyone knows the discard pile, so the held cards are known
            // by elimination (§OC-7.4).
            s.discard.remove(c);
            s.drawn.insert(c);
            s.held_public.insert(c);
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
            // "Another player draws a bonus card" (Eurasian Skylark, §PR-4.1).
            if s.cfg.has_set(data::Set::PromoUk) && !s.round_end && s.round < 4 && s.stack.iter().all(|f| !matches!(f, Frame::SetupDone)) {
                s.pending_bonus |= 1 << p.0;
            }
        }
        (Frame::RollOutside { p, slot, food, effect }, Outcome::Flag(hit)) => {
            if hit {
                let (h, col) = power::slot_of(slot);
                power::predator_succeeded(s);
                match effect {
                    // The egg may be declined when an egg can hurt (E17); the
                    // predator succeeded either way. It resolves before the
                    // predator pinks, as before.
                    OutsideEffect::LayEgg => power::offer_lay(s, p, slot, 1, true),
                    OutsideEffect::GainCache => {
                        power::gain(s, p, food, 1);
                        power::add_cache(s, p, h, col, food, 1);
                    }
                    _ => power::add_cache(s, p, h, col, food, 1),
                }
            }
        }
        (Frame::RollOutside { p, slot, food, .. }, Outcome::Count(k)) => {
            if k > 0 {
                // "Gain that many and cache them" (§EU-7.1): gained, then cached.
                let (h, col) = power::slot_of(slot);
                power::add_cache(s, p, h, col, food, k);
                if p == s.active && !s.round_end {
                    s.turn_gained |= 1 << food as u8;
                }
                power::predator_succeeded(s);
            }
        }
        (Frame::RollDice { p, slot, n, mask, use_, k, got }, Outcome::Count(x)) => {
            power::roll_result(s, p, slot, n, mask, use_, k, got, x)
        }
        (Frame::DrawHum { dest }, Outcome::Hum(id)) => hum::apply_draw(s, dest, id),
        (Frame::DrawHum { .. }, Outcome::Nothing) => {}
        (Frame::PickTrack { p }, Outcome::Count(k)) => s.player_mut(p).track_side = k,
        (Frame::DrawDeck { .. } | Frame::DrawBonus { .. } | Frame::DrawDiscard { .. }, Outcome::Nothing) => {}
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
                if surely_not_forced(s) {
                    return;
                }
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
                    Some(Frame::DrawDiscard { .. }) => s.discard.len() == 1,
                    Some(Frame::DrawHum { .. }) => hum::hum_pool(s).count_ones() == 1,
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
        if (s.pending_tuck | s.pending_nectar | s.pending_reset | s.pending_cache | s.pending_seed | s.pending_inv
            | s.pending_bonus | s.pending_upgrade)
            != 0
            && matches!(
                f,
                Frame::ActivateRow { .. }
                    | Frame::PinkAfterAction { .. }
                    | Frame::PinkAfterPlay { .. }
                    | Frame::EndTurn
                    | Frame::Power(power::PFrame::OfferPink { .. } | power::PFrame::PinkAuto { .. })
            )
        {
            if s.pending_tuck != 0 {
                power::open_tuck_pinks(s);
            } else if s.pending_nectar != 0 {
                power::open_nectar_pinks(s);
            } else if s.pending_reset != 0 {
                power::open_reset_pinks(s);
            } else {
                power::open_promo_pinks(s);
            }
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
                    s.discard_all(gone);
                    s.bonus_discard.0 |= bgone;
                    // Then every player gains 1 [nectar] (RULES-OCEANIA §OC-1.2).
                    if s.cfg.oceania() {
                        s.players[p].food[Food::Nectar as usize] += 1;
                    }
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
                s.laid_turn = 0;
                s.fed_turn = 0;
                s.verditer = 0;
                if s.cfg.promos() {
                    clear_promo_pending(s);
                }
                if s.cfg.reset_pinks() {
                    s.pending_reset = 0;
                    s.reset_foods = [0; MAX_PLAYERS];
                    for q in 0..MAX_PLAYERS {
                        s.players[q].hum_returned = 0;
                    }
                }
                s.stack.push(Frame::EndTurn);
                s.stack.push(Frame::ChooseAction);
            }
            Frame::PlaceBird { p, card, h, src, tuck } => {
                s.stack.pop();
                let c = CardId(card);
                let pl = s.player_mut(p);
                pl.hand.remove(c);
                pl.hand_public.remove(c);
                assert!(pl.spaces_in(h) < ROW_LEN);
                let col = pl.birds_in(h);
                // Rufous Hornero's placeholder eggs on this space are used
                // (paid toward its egg cost) or discarded (§AM-6.8).
                if pl.hornero_at(h).is_some_and(|(sp, _)| sp == pl.spaces_in(h)) {
                    pl.hornero[h as usize] = NO_HORNERO;
                }
                *pl.slot_mut(h, col) = MatSlot { bird: card, tucked: tuck, ..MatSlot::EMPTY };
                pl.row_len[h as usize] += 1;
                // Pinks fire after the white power and anything it chains
                // (RULES-CORE §4.3 step 6), so they go underneath.
                s.stack.push(Frame::PinkAfterPlay { h, card });
                if tuck > 0 {
                    // Paying with cards is tucking and a predator success (§EU-7.2).
                    power::predator_succeeded(s);
                    power::tucked_by(s, p);
                }
                power::promo_after_play(s, p, h, col, src);
                if src == PlaySrc::Action && power::power_of(c) == Power::AlpineSwift {
                    // The cube moves to this habitat and its action follows
                    // (Alpine Swift, RULES-PROMOS §PR-2.7).
                    let pl = s.player_mut(p);
                    pl.cubes_on[0] -= 1;
                    pl.cubes_on[1 + h as usize] += 1;
                    let a = [ActionKind::GainFood, ActionKind::LayEggs, ActionKind::DrawCards][h as usize];
                    start_action(s, p, a);
                }
                power::push_when_played(s, p, h, col);
            }
            Frame::PlaceOnTop { p, card, h, c, src } => {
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
                s.stack.push(Frame::PinkAfterPlay { h, card });
                power::predator_succeeded(s);
                power::tucked_by(s, p);
                power::promo_after_play(s, p, h, c as usize, src);
                power::push_when_played(s, p, h, c as usize);
            }
            Frame::PlaceReplace { p, card, h, c, src: _ } => {
                s.stack.pop();
                // The replaced bird is discarded (public) with its eggs and
                // food; its tucked cards leave play (`tucked_lost`, §OC-7.9).
                let cd = CardId(card);
                let pl = s.player_mut(p);
                pl.hand.remove(cd);
                pl.hand_public.remove(cd);
                let old = *pl.slot(h, c as usize);
                *pl.slot_mut(h, c as usize) = MatSlot { bird: card, wide: old.wide, ..MatSlot::EMPTY };
                pl.pink_spent &= !(1 << slot_index(h, c as usize));
                s.discard_push(CardId(old.bird));
                s.tucked_lost += old.tucked;
                s.stack.push(Frame::PinkAfterPlay { h, card });
                // "If you do": lay 4 eggs here and gain 2 [fruit]; the eggs
                // may be declined one by one when an egg can hurt (E17).
                power::gain(s, p, Food::Fruit, 2);
                power::offer_lay(s, p, slot_index(h, c as usize), 4, true);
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
            Frame::PinkAfterPlay { h, card } => {
                s.stack.pop();
                power::open_pink_after_play(s, h, CardId(card));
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
                    s.discard_all(rest);
                    s.held_public = s.held_public.minus(&rest);
                    s.aside = CardSet::EMPTY;
                }
                // Keeps whose draws found no card lapse.
                s.aside_keeps = 0;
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
                // And the hummingbird garden (RULES-AMERICAS §AM-2.4).
                if let Some(k) = hum::garden_hole(s) {
                    s.stack.push(Frame::DrawHum { dest: HumDest::Garden(k) });
                    return;
                }
                s.stack.pop();
                s.turns_this_round += 1;
                if s.turns_this_round == s.n() * turns_in_round(s, s.round as usize) {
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
                s.turn_gained = 0; // no turn is in progress
                s.laid_turn = 0;
                s.fed_turn = 0;
                s.verditer = 0;
                s.pending_tuck = 0; // no turn: tucks trigger nothing (§EU-2.1)
                s.pending_nectar = 0;
                s.pending_reset = 0;
                clear_promo_pending(s);
                s.reset_foods = [0; MAX_PLAYERS];
                for q in 0..MAX_PLAYERS {
                    s.players[q].hum_returned = 0;
                }
                s.stack.push(Frame::RoundEndScore);
                let order: SmallVec<[Seat; 5]> = s.seats_from(s.first).collect();
                for &q in order.iter().rev() {
                    s.stack.push(Frame::TealPick { p: q, done: 0 });
                }
            }
            Frame::TealPick { .. } | Frame::YellowPick { .. } if legal_steps_unchecked(s).is_empty() => {
                s.stack.pop();
            }
            Frame::GameOver => {
                s.stack.pop();
                s.round_end = false;
                s.game_end = false;
                s.over = true;
                return;
            }
            Frame::RoundEndScore => {
                s.stack.pop();
                s.round_end = false;
                let r = s.round as usize;
                if s.cfg.oceania() {
                    // Discard unused nectar before the goal (§OC-2.2, OE
                    // End of Round Reference step 2).
                    for p in 0..s.n() as usize {
                        s.players[p].food[Food::Nectar as usize] = 0;
                    }
                }
                let pts = score::goal_points(s, r);
                for p in 0..s.n() as usize {
                    s.players[p].goal_points[r] = pts[p];
                }
                for k in 0..3 {
                    if s.tray[k] != NO_BIRD {
                        s.discard_push(CardId(s.tray[k]));
                        s.tray[k] = NO_BIRD;
                    }
                }
                // The garden is discarded with the tray (Americas End of
                // Round Reference step 5), and refilled for the next round.
                hum::sweep_garden(s);
                s.players.iter_mut().for_each(|pl| pl.hum_returned = 0);
                let round_first = s.first;
                s.first = s.first.next(s.n());
                s.round += 1;
                if s.round == 4 {
                    if s.cfg.game_end_powers() {
                        // Game-end (yellow) powers, clockwise from the player
                        // who went first in round 4 (§OC-4; B:Kākāpō 20250912).
                        s.round_end = true;
                        s.game_end = true;
                        s.pending_tuck = 0;
                        s.pending_nectar = 0;
                        s.stack.push(Frame::GameOver);
                        let order: SmallVec<[Seat; 5]> = s.seats_from(round_first).collect();
                        for &q in order.iter().rev() {
                            s.stack.push(Frame::YellowPick { p: q, done: 0 });
                        }
                        continue;
                    }
                    s.over = true;
                    return;
                }
                start_round(s);
                for k in (0..3).rev() {
                    s.stack.push(Frame::DrawDeck { dest: DrawDest::Tray(k) });
                }
                if s.cfg.americas() {
                    for k in (0..5).rev() {
                        s.stack.push(Frame::DrawHum { dest: HumDest::Garden(k) });
                    }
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
            Frame::DrawDiscard { .. } if s.discard.is_empty() => {
                s.stack.pop();
            }
            Frame::DrawHum { .. } if hum::hum_pool(s) == 0 => {
                s.stack.pop();
            }
            Frame::Hum(hf) => {
                if !hum::settle(s, hf) {
                    return;
                }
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

/// No pink window opens outside a turn: forget promo triggers, and take a
/// fresh Merlin snapshot (RULES-PROMOS §PR-4.1).
fn clear_promo_pending(s: &mut GameState) {
    s.pending_cache = 0;
    s.pending_seed = 0;
    s.pending_inv = 0;
    s.pending_bonus = 0;
    s.pending_upgrade = 0;
    s.upgrade_card = NO_BIRD;
    for q in 0..s.n() as usize {
        s.players[q].flock_snap = power::flock_tucks(&s.players[q]);
    }
}

fn start_round(s: &mut GameState) {
    let cubes = turns_in_round(s, s.round as usize);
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
