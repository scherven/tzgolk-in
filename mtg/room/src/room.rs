//! A whole event: open packs, draft, build, Swiss matches.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::agent::{make_agent, random_two_colour_build, Agent};
use crate::build::validate_deck;
use crate::cards::CardPool;
use crate::draft::run_draft;
use crate::format::Format;
use crate::game::{play_game, GameRecord, GameSetup};
use crate::obs::{BuildObs, MatchMemory};
use crate::record::{BuildTrace, EventRecord, MatchRecord, RECORD_VERSION};
use crate::swiss::{key, pair_round, Standing};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomSpec {
    pub room: u64,
    pub seed: u64,
    /// One agent spec per seat; the pod size is its length.
    pub agents: Vec<String>,
    pub rounds: u8,
    pub best_of: u8,
    pub min_deck_size: usize,
    pub phase_commit: String,
    /// Record weights and board snapshots at every game decision (viewer).
    #[serde(default)]
    pub trace: bool,
}

/// Independent, reproducible sub-seeds.
pub fn derive_seed(seed: u64, tag: u64, a: u64, b: u64) -> u64 {
    // SplitMix64 over a combined key.
    let mut z = seed ^ tag.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ a.rotate_left(17) ^ b.rotate_left(41);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

const TAG_PACKS: u64 = 1;
const TAG_SEAT: u64 = 2;
const TAG_GAME: u64 = 3;
const TAG_PAIRING: u64 = 4;

pub fn run_room(spec: &RoomSpec, format: &Format, cards: &Arc<CardPool>) -> Result<EventRecord, String> {
    let started = Instant::now();
    let seats = spec.agents.len();
    if seats < 2 {
        return Err("a room needs at least 2 seats".into());
    }
    let mut agents: Vec<Box<dyn Agent>> = spec
        .agents
        .iter()
        .enumerate()
        .map(|(s, a)| make_agent(a, cards, derive_seed(spec.seed, TAG_SEAT, s as u64, 1)))
        .collect::<Result<_, _>>()?;
    let mut rngs: Vec<ChaCha8Rng> = (0..seats)
        .map(|s| ChaCha8Rng::seed_from_u64(derive_seed(spec.seed, TAG_SEAT, s as u64, 0)))
        .collect();

    // Packs and draft.
    let packs = format.open_packs(derive_seed(spec.seed, TAG_PACKS, 0, 0), seats as u8)?;
    let pack_names: Vec<Vec<Vec<String>>> = packs
        .iter()
        .map(|seat| seat.iter().map(|p| p.iter().map(|c| c.name.clone()).collect()).collect())
        .collect();
    let draft = run_draft(packs, &mut agents, &mut rngs, &format.card_list);

    // Build.
    let mut decks = Vec::with_capacity(seats);
    let mut build_errors = Vec::with_capacity(seats);
    let mut builds = Vec::with_capacity(seats);
    for seat in 0..seats {
        let obs = BuildObs {
            seat: seat as u8,
            pool: &draft.pools[seat],
            memory: &draft.memories[seat],
            card_list: &format.card_list,
            min_deck_size: spec.min_deck_size,
        };
        let built = agents[seat].build(&obs, &mut rngs[seat]);
        builds.push(BuildTrace {
            pool_weights: crate::draft::round_weights(&built.pool_weights),
            note: built.note,
        });
        let deck = built.deck;
        match validate_deck(&deck, &draft.pools[seat], spec.min_deck_size) {
            Ok(()) => {
                decks.push(deck);
                build_errors.push(None);
            }
            Err(error) => {
                decks.push(random_two_colour_build(&draft.pools[seat], spec.min_deck_size, &mut rngs[seat]));
                build_errors.push(Some(error));
            }
        }
    }

    // Swiss.
    let mut standings: Vec<Standing> = (0..seats)
        .map(|s| Standing {
            seat: s as u8,
            ..Default::default()
        })
        .collect();
    let mut played = HashSet::new();
    let mut matches = Vec::new();
    let mut pair_rng = ChaCha8Rng::seed_from_u64(derive_seed(spec.seed, TAG_PAIRING, 0, 0));
    for round in 0..spec.rounds {
        let (pairs, bye) = pair_round(round, &standings, &played, &mut pair_rng);
        if let Some(b) = bye {
            standings[b as usize].match_wins += 1;
            standings[b as usize].byes += 1;
        }
        for (table, (a, b)) in pairs.into_iter().enumerate() {
            played.insert(key(a, b));
            let record = play_match(spec, cards, &decks, &mut agents, round, table as u64, [a, b]);
            let [sa, sb] = [a as usize, b as usize];
            for game in &record.games {
                match game.winner {
                    Some(w) if w == a => {
                        standings[sa].game_wins += 1;
                        standings[sb].game_losses += 1;
                    }
                    Some(_) => {
                        standings[sb].game_wins += 1;
                        standings[sa].game_losses += 1;
                    }
                    None => {}
                }
            }
            match record.winner {
                Some(w) if w == a => {
                    standings[sa].match_wins += 1;
                    standings[sb].match_losses += 1;
                }
                Some(_) => {
                    standings[sb].match_wins += 1;
                    standings[sa].match_losses += 1;
                }
                None => {
                    standings[sa].match_draws += 1;
                    standings[sb].match_draws += 1;
                }
            }
            matches.push(record);
        }
    }

    Ok(EventRecord {
        version: RECORD_VERSION,
        room: spec.room,
        seed: spec.seed,
        phase_commit: spec.phase_commit.clone(),
        format: format.spec.clone(),
        banned: format.banned.clone(),
        agents: agents.iter().map(|a| a.label()).collect(),
        best_of: spec.best_of,
        packs: pack_names,
        picks: draft.picks,
        decks,
        build_errors,
        builds,
        matches,
        standings,
        ms: started.elapsed().as_millis() as u64,
    })
}

/// Best-of-N. Seats alternate PlayerId(0)/(1) by game so neither always sits
/// first in the engine's player order (phase decides who plays first by its
/// own CR 103.1 procedure).
fn play_match(
    spec: &RoomSpec,
    cards: &Arc<CardPool>,
    decks: &[Vec<String>],
    agents: &mut [Box<dyn Agent>],
    round: u8,
    table: u64,
    pair: [u8; 2],
) -> MatchRecord {
    let need = spec.best_of / 2 + 1;
    let mut wins = [0u8; 2];
    let mut games: Vec<GameRecord> = Vec::new();
    let mut memories = [
        MatchMemory { opponent_seat: pair[1], ..Default::default() },
        MatchMemory { opponent_seat: pair[0], ..Default::default() },
    ];
    for game_no in 0..spec.best_of {
        if wins[0] >= need || wins[1] >= need {
            break;
        }
        let order = if game_no % 2 == 0 { [0usize, 1] } else { [1, 0] };
        let seats = [pair[order[0]], pair[order[1]]];
        let seed = derive_seed(spec.seed, TAG_GAME, u64::from(round) << 32 | table, u64::from(game_no));
        let (a, b) = two_mut(agents, seats[0] as usize, seats[1] as usize);
        let record = play_game(
            GameSetup {
                cards,
                decks: [&decks[seats[0] as usize], &decks[seats[1] as usize]],
                seats,
                memories: [&memories[order[0]], &memories[order[1]]],
                seed,
                trace: spec.trace,
                start: None,
                until_turn: None,
            },
            [a.as_mut(), b.as_mut()],
        );
        // Each side learns the other's public cards and the result.
        for (i, mem) in memories.iter_mut().enumerate() {
            let opponent_player = order.iter().position(|&o| o != i).unwrap_or(0);
            mem.games_played += 1;
            mem.opponent_cards_seen.extend(record.public[opponent_player].iter().cloned());
            mem.opponent_cards_seen.sort();
            mem.opponent_cards_seen.dedup();
            mem.results.push(record.winner.map(|w| w == pair[i]));
        }
        if let Some(w) = record.winner {
            wins[usize::from(w == pair[1])] += 1;
        }
        games.push(record);
    }
    let winner = match wins[0].cmp(&wins[1]) {
        std::cmp::Ordering::Greater => Some(pair[0]),
        std::cmp::Ordering::Less => Some(pair[1]),
        std::cmp::Ordering::Equal => None,
    };
    MatchRecord {
        round,
        seats: pair,
        games,
        winner,
    }
}

fn two_mut<T>(items: &mut [T], i: usize, j: usize) -> (&mut T, &mut T) {
    assert_ne!(i, j);
    if i < j {
        let (left, right) = items.split_at_mut(j);
        (&mut left[i], &mut right[0])
    } else {
        let (left, right) = items.split_at_mut(i);
        (&mut right[0], &mut left[j])
    }
}
