//! The game state: one `Copy` struct, fixed capacity, no heap (DESIGN.md §2).

use crate::cardset::{BonusSet, CardSet};
use crate::data::{self, Goal, Set};
use crate::frame::Stack;
use crate::ids::*;

pub const NO_BIRD: u16 = u16::MAX;
/// A `GameState::deck_top` entry the viewer does not know (`determinize::view`).
pub const TOP_HIDDEN: u16 = u16::MAX - 1;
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
    /// Core plus the given expansion sets (RULES-EUROPEAN §EU-1.1: every
    /// expansion is a game option).
    pub fn with_sets(n_players: u8, sets: &[Set]) -> Config {
        let mut c = Config::core(n_players);
        for &st in sets {
            c.sets |= 1 << st as u16;
        }
        c
    }
    pub fn has_set(&self, s: Set) -> bool {
        self.sets & (1 << s as u16) != 0
    }
    /// Oceania components in play: nectar, the Oceania dice and player mats
    /// (RULES-OCEANIA §OC-1).
    pub fn oceania(&self) -> bool {
        self.has_set(Set::Oceania)
    }
    /// Asia birds in play (RULES-ASIA §AS-1).
    pub fn asia(&self) -> bool {
        self.has_set(Set::Asia)
    }
    /// Americas: hummingbirds, the hummingbird garden and track, nectar
    /// (RULES-AMERICAS §AM-1).
    pub fn americas(&self) -> bool {
        self.has_set(Set::Americas)
    }
    /// Game-end (yellow) powers exist in this game (Oceania, Asia, Americas,
    /// every promo pack: RULES-PROMOS §PR-1.3).
    pub fn game_end_powers(&self) -> bool {
        self.oceania() || self.asia() || self.americas() || self.promos()
    }
    /// Mask of the promo pack bits (RULES-PROMOS §PR-1.1).
    pub const PROMO_BITS: u16 = 1 << Set::PromoUs as u16
        | 1 << Set::PromoCa as u16
        | 1 << Set::PromoUk as u16
        | 1 << Set::PromoNz as u16
        | 1 << Set::PromoEurope as u16
        | 1 << Set::PromoAsia as u16;
    /// Any promo pack in the game.
    pub fn promos(&self) -> bool {
        self.sets & Self::PROMO_BITS != 0
    }
    /// "Another player resets the birdfeeder" pinks exist (Americas; Laughing
    /// Gull, Weka: §PR-4.1).
    pub fn reset_pinks(&self) -> bool {
        self.americas() || self.has_set(Set::PromoUs) || self.has_set(Set::PromoNz)
    }
    /// "Another player takes the draw cards action" pinks exist (Americas;
    /// Tundra Swan, Indian Courser).
    pub fn draw_pinks(&self) -> bool {
        self.americas() || self.has_set(Set::PromoUk) || self.has_set(Set::PromoAsia)
    }
    /// "Another player caches food" pinks exist (Boat-Tailed Grackle,
    /// Black-and-Yellow Broadbill, §PR-4.1).
    pub fn cache_pinks(&self) -> bool {
        self.has_set(Set::PromoUs) || self.has_set(Set::PromoAsia)
    }
    /// Is nectar in play (Oceania, or Americas' hummingbirds, §AM-1.6)?
    pub fn nectar(&self) -> bool {
        self.oceania() || self.americas()
    }
    /// Food types in play, as a mask (bit = `Food`): nectar only with Oceania
    /// or Americas.
    pub fn food_mask(&self) -> u8 {
        if self.nectar() {
            0b111111
        } else {
            0b11111
        }
    }
    /// Food types in play.
    pub fn foods(&self) -> &'static [Food] {
        if self.nectar() {
            &ALL_FOODS
        } else {
            &CORE_FOODS
        }
    }
    /// The faces of one birdfeeder die (core, or Oceania §OC-1.4).
    pub fn die_faces(&self) -> &'static [Face; 6] {
        if self.oceania() {
            &OCEANIA_DIE
        } else {
            &CORE_DIE
        }
    }
}

/// One space on a player mat.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MatSlot {
    pub bird: u16,
    pub eggs: u8,
    pub cached: [u8; N_FOOD],
    pub tucked: u8,
    /// Placed sideways, covering this bird's space and the next one
    /// (RULES-EUROPEAN §EU-4.1).
    pub wide: bool,
    /// A round's goal tile cached here: 1 point, not food (Daurian Jackdaw,
    /// RULES-PROMOS §PR-3.3).
    pub goal_tile: bool,
}

impl MatSlot {
    pub const EMPTY: MatSlot = MatSlot { bird: NO_BIRD, eggs: 0, cached: [0; N_FOOD], tucked: 0, wide: false, goal_tile: false };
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
    /// Action cubes placed this round, by row: play a bird, forest (gain
    /// food), grassland (lay eggs), wetland (draw cards). They stay until the
    /// end of the round (RULES-EUROPEAN §EU-2.2).
    pub cubes_on: [u8; 4],
    /// Pink powers triggered during another player's turn whose effect
    /// resolves at the end of that turn, by mat slot (§EU-3.4).
    pub eot_pink: u16,
    /// End-of-round goal points scored in each round.
    pub goal_points: [u8; 4],
    /// Nectar on the "spent nectar" space of each habitat (RULES-OCEANIA §OC-2.4).
    pub spent_nectar: [u8; 3],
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
    /// Bonus cards of a neighbour this player copies at game end (Greater
    /// Adjutant, Indian Vulture, RULES-ASIA §AS-3.8); `NO_COPY` if none.
    pub copied: [u8; 2],
    /// The hummingbird on each habitat's hummingbird space, `NO_HUM` if empty
    /// (RULES-AMERICAS §AM-2).
    pub hum: [u8; 3],
    /// Hummingbird track: space of the token of each group (0 = START,
    /// `data::TRACK_TOP` the last), §AM-3.
    pub track: [u8; 5],
    /// The highest space each token has reached (Crested Oropendola moves
    /// tokens down; Hummingbird Counter counts spaces "reached or exceeded").
    pub track_max: [u8; 5],
    /// Which known track side this player has (`data::TRACK_SIDES`).
    pub track_side: u8,
    /// Hummingbirds this player returned this turn: they may not be attracted
    /// again by this player this turn ("no takebacks", §AM-2.5).
    pub hum_returned: u64,
    /// Rufous Hornero's placeholder eggs: per habitat, the space they sit on
    /// (bits 0..3, 7 = none) and how many (bits 3..8) (§AM-6.8).
    pub hornero: [u8; 3],
    /// Bonus cards this player gave to another player that are still in
    /// that player's hand: known to this player (RULES-PROMOS §PR-3.4).
    pub gave_bonus: BonusSet,
    /// Cards tucked behind this player's flocking birds at the last tuck
    /// window (Merlin, §PR-4.1).
    pub flock_snap: u8,
}

/// `Player::birds`: occupied slots, row by row, left to right.
#[derive(Clone)]
pub struct Birds<'a> {
    pl: &'a Player,
    h: usize,
    c: usize,
}

impl<'a> Iterator for Birds<'a> {
    type Item = (Habitat, usize, &'a MatSlot);
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        while self.h < 3 {
            if self.c < self.pl.row_len[self.h] as usize {
                let c = self.c;
                self.c += 1;
                return Some((HABITATS[self.h], c, &self.pl.mat[self.h][c]));
            }
            self.h += 1;
            self.c = 0;
        }
        None
    }
}

/// `Player::hum` entry with no hummingbird.
pub const NO_HUM: u8 = u8::MAX;
/// `Player::hornero` entry with no placeholder egg.
pub const NO_HORNERO: u8 = 7;

/// `Player::copied` entry with no bonus card.
pub const NO_COPY: u8 = u8::MAX;

impl Player {
    pub fn slot(&self, h: Habitat, c: usize) -> &MatSlot {
        &self.mat[h as usize][c]
    }
    pub fn slot_mut(&mut self, h: Habitat, c: usize) -> &mut MatSlot {
        &mut self.mat[h as usize][c]
    }
    /// Birds in row `h` (a sideways bird counts once, §EU-4.1).
    pub fn birds_in(&self, h: Habitat) -> usize {
        self.row_len[h as usize] as usize
    }
    /// Spaces covered in row `h`: the column of the leftmost exposed space
    /// (a sideways bird covers 2, RULES-EUROPEAN §EU-4.1).
    pub fn spaces_in(&self, h: Habitat) -> usize {
        let row = &self.mat[h as usize];
        let n = self.row_len[h as usize] as usize;
        n + row[..n].iter().filter(|s| s.wide).count()
    }
    /// The first space covered by bird `c` of row `h`.
    pub fn space_of(&self, h: Habitat, c: usize) -> usize {
        c + self.mat[h as usize][..c].iter().filter(|s| s.wide).count()
    }
    /// The bird (index in the row) covering space `col` of row `h`, if any.
    pub fn bird_at_space(&self, h: Habitat, col: usize) -> Option<usize> {
        let mut sp = 0;
        for c in 0..self.birds_in(h) {
            let w = 1 + self.mat[h as usize][c].wide as usize;
            if col < sp + w {
                return Some(c);
            }
            sp += w;
        }
        None
    }
    pub fn total_birds(&self) -> usize {
        self.row_len.iter().map(|&n| n as usize).sum()
    }
    /// Is there a hummingbird on `h`'s hummingbird space (Americas)?
    pub fn has_hum(&self, h: Habitat) -> bool {
        self.hum[h as usize] != NO_HUM
    }
    /// Hummingbirds on this player's mat.
    pub fn hums(&self) -> usize {
        self.hum.iter().filter(|&&x| x != NO_HUM).count()
    }
    /// Birds in `h` for anything that counts birds: the mat's birds plus a
    /// hummingbird on its hummingbird space ("Hummingbirds Are Birds",
    /// RULES-AMERICAS §AM-2.7). Without Americas it is `birds_in`.
    pub fn count_in(&self, h: Habitat) -> usize {
        self.birds_in(h) + self.has_hum(h) as usize
    }
    /// Every bird for counting, hummingbirds included (§AM-2.7).
    pub fn count_all(&self) -> usize {
        self.total_birds() + self.hums()
    }
    /// Empty spaces in `h` for powers that count them: the 5 mat spaces not
    /// covered, plus an empty hummingbird space with Americas (§AM-2.7).
    pub fn empty_in(&self, h: Habitat, americas: bool) -> usize {
        ROW_LEN - self.spaces_in(h) + (americas && !self.has_hum(h)) as usize
    }
    /// Rufous Hornero placeholder eggs on `h`: (space, count), §AM-6.8.
    pub fn hornero_at(&self, h: Habitat) -> Option<(usize, u8)> {
        let x = self.hornero[h as usize];
        ((x & 7) != NO_HORNERO).then_some(((x & 7) as usize, x >> 3))
    }
    /// Occupied slots, row by row, left to right.
    pub fn birds(&self) -> Birds<'_> {
        Birds { pl: self, h: 0, c: 0 }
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
    /// Goal tiles already placed (setup only), bit = index into `GOAL_TILES`.
    pub goal_tiles_used: u32,

    pub players: [Player; MAX_PLAYERS],

    /// Pending work for the rest of the turn (DESIGN.md §2).
    pub stack: Stack,

    /// Cards that must be discarded from the active player's hand at the end
    /// of the turn (Black Tern family, RULES-CORE §4.7).
    pub eot_discards: u8,
    /// Did the current gain-food *action* yield a rodent (Loggerhead Shrike)?
    pub action_rodent: bool,

    /// Cards the active player drew with a "keep 1 at the end of your turn"
    /// power: held aside, unusable this turn (RULES-EUROPEAN §EU-3.5).
    pub aside: CardSet,
    /// How many "keep 1" obligations those cards carry.
    pub aside_keeps: u8,
    /// Cards drawn by a "draw N, then keep/tuck 1 of them" power while the
    /// choice is pending (Red Knot, Audouin's Gull), owned by `drawn_owner`.
    pub drawn: CardSet,
    pub drawn_owner: Seat,
    /// Each seat's committed strategy plan (crate::plan, 0 = none): an input
    /// to plan-conditioned nets (encode) and the search's prior tilt. Private:
    /// `view` and determinization keep only the observer's own.
    pub plan: [u8; MAX_PLAYERS],
    /// The publicly known cards (taken from the tray) in `aside` and `drawn`.
    pub held_public: CardSet,
    /// Food types (bit = `Food`) the active player gained this turn
    /// (European Robin, §EU-3.3).
    pub turn_gained: u8,
    /// Players (bit = seat) who tucked a card since the last pink window: the
    /// "another player tucks" pinks open when the power that tucked finishes
    /// (RULES-CORE §5.6, RULES-EUROPEAN §EU-3.4).
    pub pending_tuck: u8,
    /// Round-end powers are resolving: no turn is in progress, and pink
    /// powers do not trigger (§EU-2.1).
    pub round_end: bool,
    /// Players (bit = seat) who gained [nectar] since the last pink window
    /// (Spangled Drongo, RULES-OCEANIA §OC-7.1); opened like `pending_tuck`.
    pub pending_nectar: u8,
    /// Tucked cards no longer behind any bird: discarded with a bird that
    /// Southern Cassowary replaced (RULES-OCEANIA §OC-7.9). They stay out of
    /// play (the engine does not track which card is behind which bird).
    pub tucked_lost: u8,
    /// Bonus cards in some player's hand that every player knows (taken from
    /// the public bonus discard pile by Wrybill, §OC-7.6).
    pub bonus_public: BonusSet,
    /// Game-end (yellow) powers are resolving (RULES-OCEANIA §OC-4).
    pub game_end: bool,
    /// Mat slots of the active player's birds that received an egg this turn
    /// (Grandala, RULES-ASIA §AS-3.10).
    pub laid_turn: u16,
    /// Food types the active player gained from the birdfeeder this turn
    /// (Verditer Flycatcher, §AS-3.10).
    pub fed_turn: u8,
    /// Verditer Flycatcher this turn: 0 unused, 1 used and waiting for the
    /// food it needs, 2 done (§AS-3.10).
    pub verditer: u8,

    // ---- Americas (RULES-AMERICAS) ----
    /// Hummingbird deck (no order, as the bird deck), discard pile, and the
    /// hummingbirds being looked at (Bat Falcon) or tucked (as tucked cards).
    pub hum_deck: u64,
    pub hum_discard: u64,
    pub hum_limbo: u64,
    pub hum_tucked: u64,
    /// The hummingbird garden: 5 face-up stacks (bit = hummingbird id); a
    /// returned hummingbird covers the stack's top (§AM-2.4).
    pub garden: [u64; 5],
    /// Height of each hummingbird in its garden stack (the top is the highest).
    pub hum_h: [u8; crate::data::N_HUM],
    /// Players (bit = seat) who reset the birdfeeder since the last pink
    /// window, and the foods each reset showed (Ruddy Ground Dove family,
    /// §AM-6.10); opened like `pending_tuck`.
    pub pending_reset: u8,
    pub reset_foods: [u8; MAX_PLAYERS],
    /// The seat whose decision is being applied: the player who rerolls the
    /// feeder if it is rerolled now (§AM-6.10).
    pub actor: Seat,
    /// Cards given to `gift_owner` for a keep choice (Yellow Warbler,
    /// §AM-6.3): known to the owner and to each giver (`Player::seen`).
    pub gift: CardSet,
    pub gift_owner: Seat,

    // ---- promo packs (RULES-PROMOS) ----
    /// Cards on top of the deck whose identity someone knows (put back by
    /// Greater Scaup and family, §PR-2.2), top first, `NO_BIRD` when none.
    /// They are in `deck`; the next deck draws take them in order. Known to
    /// the players whose `seen` holds them.
    pub deck_top: [u16; 6],
    /// The most recent discards, newest first (`NO_BIRD` when none): the top
    /// of the discard pile is the first one still in `discard` (§PR-2.4).
    pub discard_top: [u16; 4],
    /// Bonus cards every player scores at game end (Lesser Prairie-Chicken, §PR-3.1).
    pub shared_bonus: BonusSet,
    /// Players (bit = seat) who cached food since the last pink window (§PR-4.1).
    pub pending_cache: u8,
    /// Players who gained [seed] / [invertebrate] since the last window.
    pub pending_seed: u8,
    pub pending_inv: u8,
    /// Players who drew a bonus card since the last window (Eurasian Skylark).
    pub pending_bonus: u8,
    /// The active player paid for a mat upgrade since the last window: bit f
    /// a food of type f, bit 6 an egg, bit 7 a card (`upgrade_card`) (§PR-4.2).
    pub pending_upgrade: u8,
    pub upgrade_card: u16,
    /// The upgrade bits of the window now open (California Scrub-Jay).
    pub upgrade_open: u8,
    /// Food paid for the bird being played (South Island Saddleback).
    pub last_paid: [u8; N_FOOD],
    /// Predator successes so far (wrapping; Yellow-Billed Magpie counts them).
    pub pred_wins: u8,
    /// Rounds (bit = round) whose goal tile a Daurian Jackdaw has cached (§PR-3.3).
    pub goal_taken: u8,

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
    /// Discard a bird card face up; it is the new top of the pile (§PR-2.4).
    /// Face up, nobody's private knowledge of it matters any more; dropping
    /// it keeps a reshuffled card hidden from whoever once knew it (review W2).
    pub fn discard_push(&mut self, c: CardId) {
        self.forget(c, 0);
        self.discard.insert(c);
        self.discard_top.copy_within(0..3, 1);
        self.discard_top[0] = c.0;
    }
    /// `c` moved to a new hidden place by a private choice (a tuck from hand,
    /// a hand card given away, a card kept or tucked from a private draw):
    /// only the players of `keep` (bit = seat) know it now, so it leaves
    /// every other player's `seen` (review W2), and enters theirs.
    pub fn know_only(&mut self, c: CardId, keep: u8) {
        for q in 0..MAX_PLAYERS {
            if keep >> q & 1 == 1 {
                self.players[q].seen.insert(c);
            } else {
                self.players[q].seen.remove(c);
            }
        }
    }
    /// `c` is no longer privately known by anyone outside `keep` (bit =
    /// seat); `keep`'s knowledge is unchanged.
    pub fn forget(&mut self, c: CardId, keep: u8) {
        for q in 0..MAX_PLAYERS {
            if keep >> q & 1 == 0 {
                self.players[q].seen.remove(c);
            }
        }
    }
    /// Bonus card `b` left a player's hand (discarded, passed on, given
    /// again): whoever gave it no longer knows where it is (P14, review W3).
    pub fn bonus_left_hand(&mut self, b: BonusId) {
        for q in 0..MAX_PLAYERS {
            self.players[q].gave_bonus.remove(b);
        }
    }
    /// Discard several cards at once: the highest id ends on top
    /// (RULES-PROMOS [DECISION] P4).
    pub fn discard_all(&mut self, cards: CardSet) {
        for c in cards.iter() {
            self.discard_push(c);
        }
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
