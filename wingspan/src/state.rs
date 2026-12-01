//! The game state: one `Copy` struct, fixed capacity, no heap (DESIGN.md §2).

use crate::cardset::{BonusSet, CardSet};
use crate::data::{self, Goal, Set};
use crate::frame::Stack;
use crate::ids::*;

pub const NO_BIRD: u16 = u16::MAX;
pub const ROW_LEN: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GoalSide {
    /// Majority, 1st/2nd/3rd (default).
    Green,
    /// 1 point per item, max 5.
    Blue,
}

/// Game options. Stored in the state so the state is self-describing.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Config {
    pub n_players: u8,
    pub goal_side: GoalSide,
    /// Bit `Set as u16` set = that set's birds are in the deck. Core only for now.
    pub sets: u16,
    /// Apply decisions that have exactly one legal step (and chance events
    /// with one outcome) automatically, so search never sees them (Q13).
    pub auto_forced: bool,
}

impl Config {
    pub fn core(n_players: u8) -> Config {
        assert!((2..=MAX_PLAYERS as u8).contains(&n_players), "2-5 players");
        Config { n_players, goal_side: GoalSide::Green, sets: 1 << Set::Core as u16, auto_forced: true }
    }
    pub fn has_set(&self, s: Set) -> bool {
        self.sets & (1 << s as u16) != 0
    }
}

/// One space on a player mat.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MatSlot {
    pub bird: u16,
    pub eggs: u8,
    pub cached: [u8; N_FOOD],
    pub tucked: u8,
}

impl MatSlot {
    pub const EMPTY: MatSlot = MatSlot { bird: NO_BIRD, eggs: 0, cached: [0; N_FOOD], tucked: 0 };
    pub fn card(&self) -> Option<CardId> {
        (self.bird != NO_BIRD).then_some(CardId(self.bird))
    }
    pub fn cached_total(&self) -> u32 {
        self.cached.iter().map(|&n| n as u32).sum()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Player {
    /// Food tokens beside the mat (public).
    pub food: [u8; N_FOOD],
    pub mat: [[MatSlot; ROW_LEN]; 3],
    pub row_len: [u8; 3],
    /// Bird cards in hand (private as a whole).
    pub hand: CardSet,
    /// The subset of `hand` every player knows (taken from the tray, etc.).
    pub hand_public: CardSet,
    pub bonus: BonusSet,
    /// Action cubes left this round.
    pub cubes: u8,
    /// End-of-round goal points scored in each round.
    pub goal_points: [u8; 4],
    /// Pink powers used since this player's last turn, by mat slot `h*5 + c`.
    pub pink_spent: u16,
    /// Cards out of every hand whose identity only this player knows: its own
    /// setup discards before the reveal, private cards it tucked from hand
    /// (DESIGN.md §3, determinization).
    pub seen: CardSet,
    /// Bonus cards held aside that only this player has seen (setup discard
    /// before the reveal, draw-2-keep-1 in progress).
    pub bonus_seen: BonusSet,
    /// Setup food discards chosen but not yet applied: setup choices are
    /// simultaneous, so nothing changes visibly until SetupDone (RULES-CORE §2.5).
    pub setup_food: [u8; N_FOOD],
}

impl Player {
    pub fn slot(&self, h: Habitat, c: usize) -> &MatSlot {
        &self.mat[h as usize][c]
    }
    pub fn slot_mut(&mut self, h: Habitat, c: usize) -> &mut MatSlot {
        &mut self.mat[h as usize][c]
    }
    pub fn birds_in(&self, h: Habitat) -> usize {
        self.row_len[h as usize] as usize
    }
    pub fn total_birds(&self) -> usize {
        self.row_len.iter().map(|&n| n as usize).sum()
    }
    /// Occupied slots, row by row, left to right.
    pub fn birds(&self) -> impl Iterator<Item = (Habitat, usize, &MatSlot)> + '_ {
        HABITATS.into_iter().flat_map(move |h| {
            (0..self.birds_in(h)).map(move |c| (h, c, &self.mat[h as usize][c]))
        })
    }
    pub fn total_eggs(&self) -> u32 {
        self.birds().map(|(_, _, s)| s.eggs as u32).sum()
    }
    pub fn total_food(&self) -> u32 {
        self.food.iter().map(|&n| n as u32).sum()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameState {
    pub cfg: Config,
    /// 0..4 during play; 4 once the game is over.
    pub round: u8,
    pub first: Seat,
    /// Whose turn it is (not always the mover: see `frame::Frame::mover`).
    pub active: Seat,
    /// Turns taken this round, all players together.
    pub turns_this_round: u8,

    pub deck: CardSet,
    pub discard: CardSet,
    /// Cards out of every pile for the moment: setup discards awaiting their
    /// simultaneous reveal (RULES-CORE §2.5), a card being looked at, etc.
    pub limbo: CardSet,
    /// Cards tucked behind birds. Their identity never matters again
    /// (RULES-CORE §1.8); the set exists so card conservation can be checked.
    pub tucked: CardSet,
    /// Tucked cards whose identity everyone saw (hunted cards, tucks of
    /// publicly known hand cards). The rest are hidden (determinization).
    pub tucked_public: CardSet,
    pub tray: [u16; 3],

    pub bonus_deck: BonusSet,
    pub bonus_discard: BonusSet,
    pub bonus_limbo: BonusSet,

    /// Dice in the birdfeeder, as counts per `Face`. 5 - total = dice outside.
    pub feeder: [u8; N_FACES],

    pub goals: [Goal; 4],
    /// Goal tiles already placed (setup only).
    pub goal_tiles_used: u8,

    pub players: [Player; MAX_PLAYERS],

    /// Pending work for the rest of the turn (DESIGN.md §2).
    pub stack: Stack,

    /// Cards that must be discarded from the active player's hand at the end
    /// of the turn (Black Tern family, RULES-CORE §4.7).
    pub eot_discards: u8,
    /// Did the current gain-food *action* yield a rodent (Loggerhead Shrike)?
    pub action_rodent: bool,

    pub over: bool,
}

impl GameState {
    pub fn n(&self) -> u8 {
        self.cfg.n_players
    }
    pub fn player(&self, s: Seat) -> &Player {
        &self.players[s.idx()]
    }
    pub fn player_mut(&mut self, s: Seat) -> &mut Player {
        &mut self.players[s.idx()]
    }
    pub fn seats(&self) -> impl Iterator<Item = Seat> {
        (0..self.cfg.n_players).map(Seat)
    }
    /// Seats in turn order starting at `from`.
    pub fn seats_from(&self, from: Seat) -> impl Iterator<Item = Seat> {
        let n = self.cfg.n_players;
        (0..n).map(move |k| Seat((from.0 + k) % n))
    }
    pub fn feeder_count(&self) -> u8 {
        self.feeder.iter().sum()
    }
    /// All dice in the feeder show one face (including a single die).
    pub fn feeder_uniform(&self) -> bool {
        let c = self.feeder_count();
        c > 0 && self.feeder.iter().any(|&k| k == c)
    }
    pub fn tray_cards(&self) -> impl Iterator<Item = CardId> + '_ {
        self.tray.iter().filter(|&&b| b != NO_BIRD).map(|&b| CardId(b))
    }

    /// Every bird card in the game, wherever it is.
    pub fn all_birds_in_game(cfg: &Config) -> CardSet {
        let mut s = CardSet::EMPTY;
        for (i, b) in data::BIRDS.iter().enumerate() {
            if cfg.has_set(b.set) {
                s.insert(CardId(i as u16));
            }
        }
        s
    }
}
