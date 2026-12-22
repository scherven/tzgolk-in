//! Observations: everything an agent may use, and nothing else.
//!
//! The room builds these; agents never receive the room, another seat's pool,
//! or an unfiltered game state (the one exception, phase's own AI, is marked
//! `privileged` and is a baseline only). See DRAFT_ROOM.md §3.

use std::cell::OnceCell;
use std::sync::Arc;

use draft_core::types::DraftCardInstance;
use engine::ai_support::CandidateAction;
use engine::game::filter_state_for_viewer;
use engine::types::game_state::GameState;
use engine::types::player::PlayerId;
use serde::{Deserialize, Serialize};

/// Pass direction for the current pack (left for packs 1 and 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Left,
    Right,
}

/// One time a pack was in front of this seat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeenPack {
    pub pack_number: u8,
    pub pick_number: u8,
    /// Card names in the pack when it arrived, in pack order.
    pub cards: Vec<String>,
    /// What this seat took from it.
    pub picked: String,
}

/// A seat's memory of the draft: every pack it has looked at. A human sees
/// these too; it is how wheels and open colours are read.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeatMemory {
    pub seen: Vec<SeenPack>,
}

impl SeatMemory {
    /// Cards that were in the pack this seat saw `laps` picks ago at the same
    /// position in the rotation and are gone now. Used for wheel reading.
    pub fn first_sight_of_current_pack(&self, pack_number: u8, pick_number: u8, pod_size: u8) -> Option<&SeenPack> {
        let lap = pod_size;
        pick_number.checked_sub(lap).and_then(|earlier| {
            self.seen
                .iter()
                .find(|seen| seen.pack_number == pack_number && seen.pick_number == earlier)
        })
    }
}

pub struct PickObs<'a> {
    pub seat: u8,
    pub pod_size: u8,
    pub pack_number: u8,
    /// 0-based pick within this pack.
    pub pick_number: u8,
    pub direction: Direction,
    pub pack: &'a [DraftCardInstance],
    /// Own picks so far, in order.
    pub pool: &'a [DraftCardInstance],
    pub memory: &'a SeatMemory,
    /// Every card that can appear in this format (public knowledge).
    pub card_list: &'a [String],
}

pub struct BuildObs<'a> {
    pub seat: u8,
    pub pool: &'a [DraftCardInstance],
    pub memory: &'a SeatMemory,
    pub card_list: &'a [String],
    pub min_deck_size: usize,
}

/// What this seat has seen of the current opponent in earlier games of the
/// match: card names that became public (cast, revealed, in a public zone).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MatchMemory {
    pub opponent_seat: u8,
    pub games_played: u8,
    pub opponent_cards_seen: Vec<String>,
    pub results: Vec<Option<bool>>,
}

/// One game decision. `view()` is the seat's filtered state (hidden zones and
/// the RNG redacted by phase's `filter_state_for_viewer`); it is computed on
/// first use so agents that do not look at the board pay nothing.
pub struct PlayObs<'a> {
    pub seat: PlayerId,
    pub candidates: &'a [CandidateAction],
    pub deck: &'a [String],
    pub match_memory: &'a MatchMemory,
    full: &'a GameState,
    view: OnceCell<GameState>,
    world: OnceCell<Arc<GameState>>,
}

impl<'a> PlayObs<'a> {
    pub(crate) fn new(
        full: &'a GameState,
        seat: PlayerId,
        candidates: &'a [CandidateAction],
        deck: &'a [String],
        match_memory: &'a MatchMemory,
    ) -> Self {
        Self {
            seat,
            candidates,
            deck,
            match_memory,
            full,
            view: OnceCell::new(),
            world: OnceCell::new(),
        }
    }

    pub fn view(&self) -> &GameState {
        self.view
            .get_or_init(|| filter_state_for_viewer(self.full, self.seat))
    }

    /// A world this seat may play forward in ([`sample_world`]).
    pub fn world(&self) -> Arc<GameState> {
        Arc::clone(self.world.get_or_init(|| Arc::new(sample_world(self.full, self.seat))))
    }
}

/// A world `seat` may search in: the real game with what the seat cannot
/// know resampled (the opponent's unseen hand and library from its deck pool,
/// by phase-ai's determinizer; the seat's own library order; the RNG).
///
/// Use it, not `view()`, to play actions forward: the view is a display
/// snapshot from which phase strips the engine's execution state (trigger
/// firings, resolution frames, continuations), so a choice inside a trigger
/// can't be played on from it. Seeded from the position, so the same
/// decision samples the same world.
pub fn sample_world(full: &GameState, seat: PlayerId) -> GameState {
    use rand::seq::SliceRandom;
    use rand::{Rng, SeedableRng};
    let seed = full.rng_seed
        ^ (u64::from(full.turn_number) << 40)
        ^ ((full.objects.len() as u64) << 20)
        ^ ((full.stack.len() as u64) << 8)
        ^ u64::from(seat.0);
    let mut r = rand_chacha::ChaCha20Rng::seed_from_u64(seed);
    let mut w = phase_ai::determinize::determinize_opponents(full, seat, &mut r);
    w.rng_seed = r.random();
    w.rng = engine::types::game_state::GameRng::seed_from_u64(w.rng_seed);
    if let Some(p) = w.players.iter_mut().find(|p| p.id == seat) {
        let mut lib: Vec<_> = p.library.iter().copied().collect();
        lib.shuffle(&mut r);
        p.library = lib.into_iter().collect();
    }
    w
}
