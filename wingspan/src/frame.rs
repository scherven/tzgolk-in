//! Pending-work frames, decision steps and chance outcomes (DESIGN.md §2–3).
//!
//! The top frame of `GameState::stack` says what happens next: a decision for
//! some seat, a chance event, or automatic bookkeeping that `engine::settle`
//! performs without asking anyone.

use crate::data::powers::{PlusThen, RevealThen};
use crate::ids::*;

/// What happens to a card drawn and shown by a promo power
/// (`DrawDest::Reveal`, RULES-PROMOS §PR-2.3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RevealKind {
    /// Discarded (or kept) per the power.
    Then(RevealThen),
    /// Discarded; 1 of this food cached per icon in its cost (Great Grey Owl).
    Count(Food),
    /// Discarded; a [forest] bird caches 1 [inv] and draws again (`u8` so far).
    Nightjar(u8),
    /// Held, shown, for Luzon Bleeding-Heart's total.
    Luck,
}

/// Where a played bird comes from (RULES-CORE §4.3, §5.19).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PlaySrc {
    /// The play-a-bird action.
    Action,
    /// A WHEN PLAYED "play an additional bird in [habitat]" power. Optional.
    Extra(Habitat),
    /// "Play another bird" in any habitat (Yellowhammer family, RULES-EUROPEAN
    /// §EU-7.7). Optional.
    Any,
    /// "Play another bird in [habitat]" with the egg cost reduced by the
    /// second field (255: ignore it) (RULES-OCEANIA §OC-7.9, §OC-7.10). Optional.
    ExtraDisc(Habitat, u8),
    /// "Play a bird" in any habitat with the egg cost reduced (Gould's Finch:
    /// 0; Grey-Headed Mannikin: 1) (§OC-7.10). Optional.
    AnyDisc(u8),
    /// "Pay X. If you do, play another bird in [habitat]" after the payment
    /// (Common Moorhen family, §EU-7.7; Magpie-Lark, §OC-7.10), egg cost
    /// reduced by the second field (255: ignore it). Stop is offered only
    /// when no bird can be played: stopping after paying is dominated by not
    /// paying (DESIGN §3.1). A payment with value of its own ([nectar], an
    /// egg that can hurt; [DECISION] E15) is followed by `Extra` instead.
    Paid(Habitat, u8),
    /// "Play another bird in [habitat]; you may ignore 1 [food] or 1 egg in
    /// its cost" before the choice of which (Small Minivet, Trumpeter Finch,
    /// RULES-ASIA §AS-5.7). Optional.
    Ignore(Habitat, Food),
    /// The same, ignoring 1 [food] of the food cost (the egg cost is paid).
    ExtraFood(Habitat, Food),
    /// "Play another bird in this column, leaving no empty spaces to its
    /// left": into a habitat whose leftmost exposed space is this column
    /// (Correndera Pipit family, RULES-AMERICAS §AM-6.9). Optional.
    Column(u8),
    /// "Play an additional bird in [habitat]", then the `PlusThen` effect of
    /// the bird at mat slot `u8` (RULES-PROMOS §PR-2.1). Optional.
    Plus(Habitat, PlusThen, u8),
    /// "Play a bird from the tray", paying its costs (Black-Capped Chickadee). Optional.
    Tray,
    /// A bird of `GameState::drawn`, for free, by a game-end power of the
    /// bird at slot `u8` (`true`: Yellow-Eyed Penguin's [fish] follow) (§PR-2.1).
    Drawn(u8, bool),
}

impl PlaySrc {
    /// Eggs taken off the column's egg cost.
    pub fn egg_discount(self) -> u8 {
        match self {
            PlaySrc::ExtraDisc(_, d) | PlaySrc::AnyDisc(d) | PlaySrc::Paid(_, d) => d,
            PlaySrc::Drawn(..) => 255,
            _ => 0,
        }
    }
    /// The food ignored in the food cost, if any.
    pub fn food_ignored(self) -> Option<Food> {
        match self {
            PlaySrc::ExtraFood(_, f) => Some(f),
            _ => None,
        }
    }
    /// May the bird go into `h`?
    pub fn allows(self, h: Habitat) -> bool {
        match self {
            // The column is checked against the mat (`engine::src_ok`).
            PlaySrc::Action | PlaySrc::Any | PlaySrc::AnyDisc(_) | PlaySrc::Column(_) | PlaySrc::Tray | PlaySrc::Drawn(..) => true,
            PlaySrc::Plus(x, ..) => x == h,
            PlaySrc::Extra(x)
            | PlaySrc::ExtraDisc(x, _)
            | PlaySrc::Paid(x, _)
            | PlaySrc::Ignore(x, _)
            | PlaySrc::ExtraFood(x, _) => x == h,
        }
    }
    /// Is playing optional (a power's "play another bird")?
    pub fn optional(self) -> bool {
        !matches!(self, PlaySrc::Action)
    }
    /// Played for free: no food and no egg cost (§PR-2.1).
    pub fn free(self) -> bool {
        matches!(self, PlaySrc::Drawn(..))
    }
}

/// What a "look at a card from the deck" predator checks (RULES-OCEANIA
/// §OC-7.5). Star wingspans are wild (§OC-1.6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HuntTest {
    /// Wingspan less than this.
    Below(u16),
    /// Wingspan over this.
    Over(u16),
    /// The bird can live in this habitat.
    LivesIn(Habitat),
    /// The food cost shows one of these foods (bit = `Food`; wild does not count).
    CostHas(u8),
}

/// Where cards drawn by a `DrawCards` frame go.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DrawTo {
    Hand,
    /// Held aside until the end of the turn (Great Crested Grebe, §EU-3.5).
    Aside,
    /// Held for a "keep 1 of them" choice (Red Knot, §EU-7.8).
    Drawn,
}

/// What a roll of the dice outside the feeder does (RULES-CORE §5.13).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OutsideEffect {
    /// Cache 1 of the food on the predator if any die shows it.
    Cache1,
    /// Lay 1 egg on the predator if any die shows it (Eleonora's Falcon).
    LayEgg,
    /// Gain one food per matching die and cache them (Northern Gannet).
    CacheEach,
    /// Gain 1 of the food and cache 1 more from the supply (Northern Saw-Whet Owl).
    GainCache,
}

/// Who receives a card drawn from the deck.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DrawDest {
    /// Into a hand, privately (deck draws are never seen by others).
    Hand(Seat),
    /// Face up into tray slot k.
    Tray(u8),
    /// Setup deal: into a hand, privately.
    Deal(Seat),
    /// Tucked face down behind the bird at mat slot `slot` of `p` (hidden).
    Tuck { p: Seat, slot: u8 },
    /// Hunt: revealed (Q8); tucked behind `slot` if wingspan < `below`, else discarded.
    Hunt { p: Seat, slot: u8, below: u16 },
    /// Face up into the shared draft pool (`GameState::limbo`, Oystercatcher).
    Pool,
    /// Held aside by the active player (`GameState::aside`, §EU-3.5), privately.
    Aside(Seat),
    /// Held for a keep/tuck choice (`GameState::drawn`, §EU-7.8), privately.
    Drawn(Seat),
    /// Oceania hunt: revealed; tucked behind `slot` if `test` passes (then 1
    /// `cache` from the supply on it), else discarded (§OC-7.5).
    HuntX { p: Seat, slot: u8, test: HuntTest, cache: Option<Food> },
    /// Little Penguin: discarded face up; cache 1 [fish] on `slot` per [fish]
    /// in its cost (§OC-7.5).
    Penguin { p: Seat, slot: u8 },
    /// Eurasian Eagle-Owl family: revealed, held in `GameState::drawn` for
    /// `p` until tucked behind `slot` or discarded (RULES-ASIA §AS-3.3).
    Owl { p: Seat, slot: u8 },
    /// Revealed; `p` keeps it if `test` passes, else it is discarded (Little
    /// Egret, Plumbeous Redstart, §AS-5.4).
    KeepIf { p: Seat, test: HuntTest },
    /// Revealed; if its food cost shows a food of `mask` it is tucked behind
    /// `slot` (`tuck_match`) or discarded for 1 of that food, else the other
    /// way round (Hooded Siskin, Blue-Headed Parrot, RULES-AMERICAS §AM-6.3).
    CostSort { p: Seat, slot: u8, mask: u8, tuck_match: bool },
    /// Revealed for `p`'s promo power at `slot` (RULES-PROMOS §PR-2.3).
    Reveal { p: Seat, slot: u8, kind: RevealKind },
}

/// Where a hummingbird drawn from the hummingbird deck goes (RULES-AMERICAS
/// §AM-2). Hummingbird cards are always face up.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HumDest {
    /// Onto garden space k (setup, end-of-turn refill, round reset).
    Garden(u8),
    /// Onto `p`'s hummingbird space in `h` (setup: the grassland).
    Mat { p: Seat, h: Habitat },
    /// Attracted from the deck to `p`'s space in `h`: its benefit follows.
    Attract { p: Seat, h: Habitat },
    /// Looked at by `p`'s Bat Falcon (`GameState::hum_limbo`), revealed.
    Look { p: Seat },
}

/// What a roll of "any" dice is for (RULES-ASIA §AS-3.1–3.2). The outcome is
/// `Outcome::Count`: the mask of the foods of `mask` shown (bit = `Food`),
/// or, for `Rodents`, how many dice show [rodent].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RollUse {
    /// Push your luck: a hit caches 1 food on `slot`; `k` rolls done and the
    /// foods cached so far in `got` (3 bits each); a miss returns them.
    PushLuck,
    /// Cache 1 of the single food in `mask` on `slot` if it shows.
    Cache1,
    /// Gain 1 of the single food in `mask` if it shows; it may be cached on
    /// `slot` (Stork-Billed Kingfisher).
    GainMayCache,
    /// Gain 1 food of a type shown (Desert Wheatear family, Olive-Backed Sunbird).
    GainShown,
    /// Philippine Eagle: `got` [rodent] kept, `k` rolls done; 3+ wins.
    Rodents,
    // ---- promo packs (RULES-PROMOS §PR-2.5) ----
    /// The foods on the rolled face and on its opposite face (Black-and-White Warbler).
    Opposite,
    /// Up to 3 rolls of 1 die until a food of `mask` shows (Piping Plover).
    Plover,
    /// The feeder's dice: the foods of `mask` shown, 1 of each cached
    /// (Western Screech-Owl).
    CacheEach,
    /// [fish] over 3 rolls of the `n` dice (Tufted Puffin): a count.
    Puffin,
}

/// Which basic action a pink window follows (RULES-CORE §5.6).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ActionKind {
    PlayBird,
    GainFood,
    LayEggs,
    DrawCards,
}

pub const ACTIONS: [ActionKind; 4] =
    [ActionKind::PlayBird, ActionKind::GainFood, ActionKind::LayEggs, ActionKind::DrawCards];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Frame {
    // ---- setup (RULES-CORE §2) -------------------------------------------
    /// Chance: place the goal tile for round `round`, random tile and side.
    PickGoal { round: u8 },
    /// Chance: choose the first player (RULES-CORE §2.6, Q4: before dealing).
    PickFirst,
    /// Chance: roll all 5 dice into the feeder.
    RollFeeder,
    /// Chance: draw one bird from the deck to `dest`.
    DrawDeck { dest: DrawDest },
    /// Chance: deal one bonus card to `p` (private); `to_limbo` holds it aside
    /// for a draw-2-keep-1 choice.
    DrawBonus { p: Seat, to_limbo: bool },
    /// Chance: roll the dice outside the feeder for the predator at `slot`.
    RollOutside { p: Seat, slot: u8, food: Food, effect: OutsideEffect },
    /// Chance: draw a card from the (public) discard pile, held for `p`'s
    /// choice (Australian Ibis, RULES-OCEANIA §OC-7.4).
    DrawDiscard { p: Seat },
    /// Chance: roll `n` dice outside the birdfeeder for `p`'s power at
    /// `slot` (RULES-ASIA §AS-3.1).
    RollDice { p: Seat, slot: u8, n: u8, mask: u8, use_: RollUse, k: u8, got: u16 },
    /// Decision (p): discard a dealt bird (ids ascending, >= `min_id`), or Stop.
    SetupDiscardBird { p: Seat, min_id: u16 },
    /// Decision (p): discard `left` food tokens, types non-decreasing from `min`.
    SetupDiscardFood { p: Seat, left: u8, min: u8 },
    /// Decision (p): keep one of the two dealt bonus cards.
    SetupKeepBonus { p: Seat },
    /// Auto: reveal setup discards, start round 1.
    SetupDone,

    // ---- turn ---------------------------------------------------------------
    /// Auto: begin the active player's turn.
    TurnStart,
    /// Decision (active): one of the 4 actions.
    ChooseAction,

    /// Decision (p): which bird to play (or Stop if `src` is optional).
    PlayPick { p: Seat, src: PlaySrc },
    /// Decision (p): which habitat to play `card` into.
    PlayHabitat { p: Seat, card: u16, src: PlaySrc },
    /// Decision (p): remove one egg (slot index >= `min_slot`) toward the egg cost.
    PlayEggs { p: Seat, card: u16, h: Habitat, left: u8, min_slot: u8, src: PlaySrc },
    /// Decision (p): pay one more [rodent] of the cost with a card from hand
    /// (id >= `min_id`), or Stop (Bonelli's Eagle family, §EU-7.2).
    /// `used` cards are already paid (tucked when the bird is placed).
    PlayCards { p: Seat, card: u16, h: Habitat, used: u8, min_id: u16, src: PlaySrc },
    /// Decision (p): pay the next food token, types non-decreasing from `min`.
    /// `paid` holds what has been paid so far (already removed from supply).
    /// `rodent_cards`: rodents of the cost already paid with cards.
    PlayFood { p: Seat, card: u16, h: Habitat, paid: [u8; N_FOOD], min: u8, src: PlaySrc, rodent_cards: u8 },
    /// Auto: put `card` on the mat, then its WHEN PLAYED power and pink windows.
    /// `tuck`: cards paid for the cost, tucked behind it (§EU-7.2).
    PlaceBird { p: Seat, card: u16, h: Habitat, src: PlaySrc, tuck: u8 },
    /// Auto: play `card` on top of the bird at (h, c) instead of paying its
    /// costs (Common Buzzard family, §EU-7.1).
    PlaceOnTop { p: Seat, card: u16, h: Habitat, c: u8, src: PlaySrc },

    /// Decision (p): take one die from the feeder, reset it, or Stop.
    /// `stop`: may stop early (not after paying for the bonus die).
    TakeDice { p: Seat, left: u8, action: bool, stop: bool },
    /// Decision (p): discard a bird from hand for one more die, or Skip.
    FoodBonus { p: Seat },
    /// Decision (p): lay an egg (slot index >= `min_slot`), or Stop.
    /// `stop`: may stop early (not after paying for the bonus egg).
    LayEggs { p: Seat, left: u8, min_slot: u8, stop: bool },
    /// Decision (p): pay one food for one more egg, or Skip.
    /// `min_slot` continues the main lay's canonical order (RULES-CORE §4.5).
    EggBonus { p: Seat, min_slot: u8 },
    /// Decision (p): take a tray card (id >= `min_id`), draw from the deck, or Stop.
    /// Consecutive tray picks go in ascending id (they commute); a deck draw
    /// resets `min_id` because it reveals information.
    /// `eot`: the first card drawn creates an end-of-turn discard (Black Tern
    /// family). `stop`: may stop early (the action may; powers draw in full).
    DrawCards { p: Seat, left: u8, min_id: u16, eot: bool, stop: bool, to: DrawTo },
    /// Decision (p): discard an egg for one more card, or Skip. With Oceania
    /// also 1 [nectar] instead of the egg (§OC-3).
    CardBonus { p: Seat },
    /// Decision (p): discard 1 food to reset the birdfeeder (forest) or the
    /// tray (wetland) before gaining, or Stop (Oceania mat, §OC-3.2).
    MatReset { p: Seat, row: Habitat },
    /// Decision (p): discard 1 card or 1 food for 1 more egg, `left` times at
    /// most (Oceania mat, §OC-3.1). Payments go in non-decreasing `min_pay`
    /// order (food index, then 6 + card id): they commute.
    EggBonus2 { p: Seat, min_slot: u8, left: u8, min_pay: u16 },

    /// Auto: offer brown powers in row `h` from column `col` leftwards.
    ActivateRow { p: Seat, h: Habitat, col: i8 },
    /// Decision (p): use the brown power at (h, col)?
    OfferBrown { p: Seat, h: Habitat, col: u8 },

    /// Auto: open pink windows for opponents after `action` by the active player.
    PinkAfterAction { action: ActionKind },
    /// Auto: open pink windows after the active player played `card` into `h`.
    PinkAfterPlay { h: Habitat, card: u16 },

    /// Decision (active): keep one card held aside; the rest are discarded
    /// (Great Crested Grebe family, §EU-3.5).
    AsideKeep { min_id: u16 },
    /// Decision (active): discard a card for an end-of-turn obligation.
    /// Discards in ascending id order (they commute).
    EndTurnDiscard { min_id: u16 },
    /// Auto: end-of-turn obligations, tray refill, next turn or round end.
    EndTurn,
    /// Auto: end-of-round steps (RULES-CORE §3.3, RULES-EUROPEAN §EU-2.1):
    /// opens the round-end (teal) powers, then `RoundEndScore`.
    RoundEnd,
    /// Decision (p): resolve one of p's round-end powers not yet resolved
    /// (`done`, by mat slot), or Stop (decline the rest).
    TealPick { p: Seat, done: u16 },
    /// Auto: score the goal, remove cubes, sweep the tray, rotate first player.
    RoundEndScore,
    /// Decision (p): resolve one of p's game-end (yellow) powers not yet
    /// resolved (`done`, by mat slot), or Stop (RULES-OCEANIA §OC-4).
    YellowPick { p: Seat, done: u16 },
    /// Auto: the game is over.
    GameOver,
    /// Auto: put `card` in place of the bird at (h, c), which is discarded
    /// with its eggs, food and tucked cards (Southern Cassowary, §OC-7.9).
    PlaceReplace { p: Seat, card: u16, h: Habitat, c: u8, src: PlaySrc },

    /// Decision (p): ignore 1 egg (Yes) or 1 `food` (No) of `card`'s cost
    /// (Small Minivet, Trumpeter Finch, RULES-ASIA §AS-5.7).
    PlayIgnore { p: Seat, card: u16, h: Habitat, food: Food },

    // ---- Americas (RULES-AMERICAS) ------------------------------------------
    /// Chance: draw one hummingbird card to `dest` (face up).
    DrawHum { dest: HumDest },
    /// Chance: the side of `p`'s hummingbird track (setup, §AM-1.3).
    PickTrack { p: Seat },
    /// A hummingbird action's frame (decision or automatic): see `hum::HFrame`.
    Hum(crate::hum::HFrame),

    /// A power's own frame (decision or automatic): see `power::PFrame`.
    Power(crate::power::PFrame),

    // ---- promo packs (RULES-PROMOS) -------------------------------------------
    /// Chance: the top card of the discard pile, not known since a shuffle,
    /// is revealed (uniform over the pile) (§PR-2.4).
    RevealTop,
    /// Chance: a card of the shuffled discard pile into the shared pool
    /// (`GameState::limbo`, face up) (Variable Oystercatcher).
    DiscardToPool,
    /// Chance: a bonus card of the shuffled bonus discard pile into
    /// `bonus_limbo`, shown to all (Steppe Eagle).
    BonusDiscardDraw { p: Seat },
}

/// A decision. Every variant maps to a fixed global id (`Step::index`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Step {
    Action(u8),
    Card(CardId),
    Bonus(BonusId),
    Habitat(Habitat),
    /// A mat slot of the mover: (habitat, column).
    Slot(Habitat, u8),
    Food(Food),
    /// Take a die showing `Face`, gaining `Food` (differs only for the dual face).
    Die(Face, Food),
    /// Reroll the whole birdfeeder (RULES-CORE §6.3).
    Reset,
    /// Draw from the deck.
    Deck,
    Seat(Seat),
    Yes,
    No,
    /// Stop / skip / decline.
    Stop,
    /// A space of the hummingbird garden (Americas, 0..5).
    Garden(u8),
    /// A hummingbird group / track column (Americas, 0..5).
    Group(u8),
}

pub const N_CARD_IDS: usize = 768;
pub const N_BONUS_IDS: usize = 128;

impl Step {
    /// Dense, fixed global action id (DESIGN.md §3).
    pub fn index(self) -> u16 {
        const CARD: usize = 0;
        const BONUS: usize = CARD + N_CARD_IDS;
        const ACT: usize = BONUS + N_BONUS_IDS;
        const HAB: usize = ACT + 4;
        const SLOT: usize = HAB + 3;
        const FOOD: usize = SLOT + 15;
        const DIE: usize = FOOD + N_FOOD;
        const SEAT: usize = DIE + 11;
        const CTRL: usize = SEAT + MAX_PLAYERS;
        (match self {
            Step::Card(c) => CARD + c.0 as usize,
            Step::Bonus(b) => BONUS + b.0 as usize,
            Step::Action(a) => ACT + a as usize,
            Step::Habitat(h) => HAB + h as usize,
            Step::Slot(h, c) => SLOT + h as usize * 5 + c as usize,
            Step::Food(f) => FOOD + f as usize,
            Step::Die(face, food) => {
                DIE + match (face, food) {
                    (Face::InvertebrateSeed, Food::Invertebrate) => 5,
                    (Face::InvertebrateSeed, _) => 6,
                    (Face::NectarFruit, Food::Nectar) => 7,
                    (Face::NectarFruit, _) => 8,
                    (Face::NectarSeed, Food::Nectar) => 9,
                    (Face::NectarSeed, _) => 10,
                    (f, _) => f as usize,
                }
            }
            Step::Seat(s) => SEAT + s.idx(),
            Step::Reset => CTRL,
            Step::Deck => CTRL + 1,
            Step::Yes => CTRL + 2,
            Step::No => CTRL + 3,
            Step::Stop => CTRL + 4,
            Step::Garden(k) => CTRL + 5 + k as usize,
            Step::Group(g) => CTRL + 10 + g as usize,
        }) as u16
    }
}

/// Size of the fixed action space.
pub const N_STEP_IDS: usize = N_CARD_IDS + N_BONUS_IDS + 4 + 3 + 15 + N_FOOD + 11 + MAX_PLAYERS + 5 + 10;

/// The result of a chance event.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Outcome {
    Card(CardId),
    Bonus(BonusId),
    /// Face counts of the dice rolled.
    Dice([u8; N_FACES]),
    /// Goal placement: (tile index, side B?).
    Goal(u8, bool),
    Seat(Seat),
    Flag(bool),
    /// How many dice showed the food (Northern Gannet).
    Count(u8),
    /// The event cannot happen (e.g. no card left anywhere).
    Nothing,
    /// A hummingbird card (Americas).
    Hum(u8),
}

pub const STACK_CAP: usize = 48;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Stack {
    frames: [Frame; STACK_CAP],
    len: u8,
}

impl Stack {
    pub const fn new() -> Stack {
        Stack { frames: [Frame::EndTurn; STACK_CAP], len: 0 }
    }
    pub fn push(&mut self, f: Frame) {
        assert!((self.len as usize) < STACK_CAP, "frame stack overflow: {:?}", &self.frames[..]);
        self.frames[self.len as usize] = f;
        self.len += 1;
    }
    pub fn pop(&mut self) -> Option<Frame> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        let f = self.frames[self.len as usize];
        // Clear the slot so derived Eq/Hash see only live frames.
        self.frames[self.len as usize] = Frame::EndTurn;
        Some(f)
    }
    pub fn top(&self) -> Option<&Frame> {
        self.len.checked_sub(1).map(|i| &self.frames[i as usize])
    }
    pub fn top_mut(&mut self) -> Option<&mut Frame> {
        self.len.checked_sub(1).map(move |i| &mut self.frames[i as usize])
    }
    pub fn len(&self) -> usize {
        self.len as usize
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn iter(&self) -> impl Iterator<Item = &Frame> {
        self.frames[..self.len as usize].iter()
    }
    /// Frames from the top down, mutably.
    pub fn iter_mut_from_top(&mut self) -> impl Iterator<Item = &mut Frame> {
        self.frames[..self.len as usize].iter_mut().rev()
    }
}

impl Default for Stack {
    fn default() -> Self {
        Stack::new()
    }
}
