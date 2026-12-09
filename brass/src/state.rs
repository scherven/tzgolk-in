//! Game state: one `Copy` struct, fixed capacity, no heap.

use crate::data::*;

pub const MAX_P: usize = 4;
pub const NONE: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Config {
    pub n_players: u8,
}
impl Config {
    pub fn new(n_players: u8) -> Config {
        assert!((2..=4).contains(&n_players), "Brass: Birmingham is 2-4 players");
        Config { n_players }
    }
}

/// One build space on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Slot {
    /// Owning seat, or NONE when undeveloped.
    pub owner: u8,
    pub ind: u8,
    /// Index into `MAT[ind]` (identifies level and stats).
    pub tix: u8,
    pub flipped: bool,
    /// Coal / iron / beer on the tile.
    pub cubes: u8,
}
impl Slot {
    pub const EMPTY: Slot = Slot { owner: NONE, ind: 0, tix: 0, flipped: false, cubes: 0 };
    pub fn tile(&self) -> &'static Tile {
        tile(self.ind, self.tix)
    }
    pub fn is_empty(&self) -> bool {
        self.owner == NONE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Player {
    pub money: i32,
    pub vp: i32,
    /// Progress Track space of the Income Marker (0..=99, space 10 = level 0).
    pub inc: u8,
    /// Money spent this round (on the Character tile).
    pub spent: i32,
    /// Per industry: tiles already gone from the mat (next tile = MAT[ind][mat[ind]]).
    pub mat: [u8; N_IND],
    /// Hand as counts per card kind.
    pub hand: [u8; N_CARD],
    /// Canal-era face-down discard (hidden), or NONE.
    pub facedown: u8,
    /// Where `vp` came from (bookkeeping for analysis, not a rule):
    /// [industry 0..6] = flipped tiles of that industry plus merchant VP
    /// bonuses for selling it, [VP_LINKS] = links, [VP_OTHER] = shortfall
    /// losses. Sums to `vp`.
    pub vp_src: [i16; N_VP_SRC],
}

pub const VP_LINKS: usize = 6;
pub const VP_OTHER: usize = 7;
pub const N_VP_SRC: usize = 8;
impl Player {
    pub fn hand_size(&self) -> u8 {
        self.hand.iter().sum()
    }
    pub fn income(&self) -> i32 {
        income_level(self.inc)
    }
    pub fn next_tile(&self, ind: u8) -> Option<u8> {
        let i = self.mat[ind as usize];
        if (i as usize) < MAT[ind as usize].len() {
            Some(i)
        } else {
            None
        }
    }
    pub fn has_wild(&self) -> bool {
        self.hand[WILD_LOC as usize] > 0 || self.hand[WILD_IND as usize] > 0
    }
}

/// What beer is being consumed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BeerFor {
    /// Selling the tile in `slot` to a Merchant at `mloc`; `mused`: merchant
    /// beer already taken for this sale.
    Sell { slot: u8, mloc: u8, mused: bool },
    /// The second rail Link of a Network action.
    Rail { link: u8 },
}

/// Pending work. The top frame is either a decision, a chance event, or an
/// automatic step that `settle` resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Frame {
    /// Chance: the merchant tile for merchant space `space`.
    SetupMerchant { space: u8 },
    /// Chance: who takes position `pos` on the Turn Order Track.
    SetupOrder { pos: u8 },
    /// Chance: draw `n` cards into seat `p`'s hand.
    Deal { p: u8, n: u8 },
    /// Chance: seat `p`'s face-down Discard Pile card (Canal setup).
    DealFacedown { p: u8 },
    StartRound,
    /// Decision: the current player picks an action (or the turn ends).
    Act,
    NextTurn,
    RoundEnd,
    /// Pay income to the player at turn-order position `idx`.
    Income { idx: u8 },
    /// Decision: seat `p` removes Industry tiles to cover `owed`.
    Shortfall { p: u8, owed: u8 },
    EraCheck,
    /// Decision: discard `n` more cards for the current action.
    Discard { n: u8 },
    /// Consume `n` coal for something at `locs[..nt]`.
    Coal { locs: [u8; 3], nt: u8, n: u8 },
    Iron { n: u8 },
    Beer { tgt: BeerFor, n: u8 },
    /// Place the tile being built.
    FinishBuild { slot: u8, ind: u8, tix: u8 },
    /// Decision: second rail Link or stop.
    NetworkMore,
    /// Decision: develop a second tile or stop.
    DevelopMore,
    /// Decision: sell another tile or stop.
    SellMore,
    FlipSold { slot: u8 },
    /// Decision: Gloucester's Develop bonus (or decline).
    Gloucester,
    /// Scout: take the two Wild cards.
    GainWilds,
}

pub const STACK_CAP: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stack {
    pub frames: [Frame; STACK_CAP],
    pub len: u8,
}
impl Stack {
    pub fn new() -> Stack {
        Stack { frames: [Frame::StartRound; STACK_CAP], len: 0 }
    }
    pub fn push(&mut self, f: Frame) {
        assert!((self.len as usize) < STACK_CAP, "frame stack overflow: {:?}", &self.frames[..self.len as usize]);
        self.frames[self.len as usize] = f;
        self.len += 1;
    }
    pub fn pop(&mut self) -> Option<Frame> {
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            Some(self.frames[self.len as usize])
        }
    }
    pub fn top(&self) -> Option<Frame> {
        if self.len == 0 {
            None
        } else {
            Some(self.frames[self.len as usize - 1])
        }
    }
    pub fn top_mut(&mut self) -> Option<&mut Frame> {
        if self.len == 0 {
            None
        } else {
            Some(&mut self.frames[self.len as usize - 1])
        }
    }
    pub fn iter(&self) -> impl Iterator<Item = &Frame> {
        self.frames[..self.len as usize].iter()
    }
}
impl Default for Stack {
    fn default() -> Self {
        Stack::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameState {
    pub n: u8,
    /// 0 = Canal Era, 1 = Rail Era.
    pub era: u8,
    /// Round within the era, from 1.
    pub round: u8,
    /// Seats in turn order.
    pub order: [u8; MAX_P],
    /// Position in `order` of the player whose turn it is.
    pub turn: u8,
    /// Actions left in the current turn.
    pub actions: u8,
    pub players: [Player; MAX_P],
    pub slots: [Slot; N_SLOT],
    /// Owner of each line's Link tile, or NONE.
    pub links: [u8; N_LINK],
    pub mtile: [u8; N_MSPACE],
    pub mbeer: [bool; N_MSPACE],
    pub coal: u8,
    pub iron: u8,
    /// Draw Deck contents (no order: drawing is a chance event).
    pub deck: [u8; N_CARD],
    /// Face-up discards this era (public), per card kind.
    pub discards: [u8; N_CARD],
    /// Setup: merchant tiles not yet placed; seats not yet on the track.
    pub mpool: [u8; N_MKIND],
    pub opool: u8,
    pub stack: Stack,
    pub over: bool,
}

impl GameState {
    pub fn composition(&self) -> &'static [u8; N_CARD] {
        &DECK[self.n as usize - 2]
    }
    pub fn seats(&self) -> std::ops::Range<u8> {
        0..self.n
    }
    pub fn deck_size(&self) -> u8 {
        self.deck.iter().sum()
    }
    /// The seat whose decision it is (current player, or a shortfall payer).
    pub fn current(&self) -> u8 {
        match self.stack.top() {
            Some(Frame::Shortfall { p, .. }) => p,
            _ => self.order[self.turn.min(self.n - 1) as usize],
        }
    }
}
