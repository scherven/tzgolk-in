//! `aky-play check WHAT ...`: the large versions of the tests, for proof runs and
//! experiment records. Each prints one JSON line of counts, then "ok" or the first
//! differences, and ends with exit code 1 if anything differs. Work is done in
//! parts by several threads (`--threads`, 5 by default); games are numbered from
//! `--seed`, so a run can be continued by its next number.
//!
//! | WHAT | what it proves | options |
//! |---|---|---|
//! | `encoder` | encoding a view made from phase gives phase's own bytes, ids and rows, over real phase games (heuristic, random and floor players, both seats); it prints whether MTG_COMBAT_OBS is on, and is run once with it and once without | `--games N` |
//! | `golden` | writes `tests/golden/encoder.jsonl` from such games | `--games N` |
//! | `reader` | the positions of `tests/positions.json` give equal views from both engines | `--only NAME` |
//! | `leaks` | a world with other hidden cards, read anew from the engine, looks the same to the seat, at every decision of N games ([`leaks`]) | `--games N` |
//! | `replay` | the same seed and actions give the same decisions, inputs and end; and a game from its action ids alone ([`replay`]) | `--games N` |
//! | `sound` | N random games: no panic, no unforeseen question, nothing unknown, no option without id, under 1% cut off | `--games N` |
//! | `rules` | on phase's games and with phase's look-aheads the floor's rules here say what phase's floor says (`floor/against.rs`) | `--games N` |
//! | `floors` | both floors on the same positions: facts and advice side by side | `--only NAME` |
//! | `games` | per-game counts by question kind (options, one-option share), as phase's from `room games --trace` | `--games N --a BOT --b BOT` |
//! | `speed` | thousands of decisions a second and microseconds per decision of each part (settle, view, encode, floor), one thread, against the targets of the README | `--games N` |
//!
//! `encoder` wants every byte equal to phase's own, with `Decision::like_phase` on,
//! and nothing "nearly" equal. It counts apart, and prints: rows in which a number is
//! dropped only by phase (`support::dropped_numbers`), and decisions a view can't
//! hold, by kind. A kind that isn't in [`EXPECTED`] makes it fail.
//!
//! selfplay's own `replay-check` compares final scores only: it isn't enough here.
//!
//! W4 owns this file and `sound`, `games`, `speed`, `main`; W2 writes `encoder` and
//! `golden`, W1 `reader`, W6 `floors`, each in a function of its own file or here.
//! `leaks` and `replay` are written.

use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::game::Game;

use crate::game::AkyGame;
use crate::support::Inputs;

/// Decisions of phase's a view can't hold: the text of `from_phase`'s error before
/// the ":", and why that is no loss.
pub const EXPECTED: [(&str, &str); 3] = [
    ("payment_mode", "phase stops before a Treasure is used up; here mana is paid without asking"),
    ("mana_payment", "phase asks how to pay; here mana is paid without asking"),
    ("whole_declaration", "a list of whole attacks or blocks: only seats that aren't asked in steps, and after a refusal"),
];

pub fn main(args: &[String]) {
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("encoder") => crate::check_encoder::encoder(rest),
        Some("golden") => crate::check_encoder::golden(rest),
        Some("rules") => done(crate::floor::against::check_rules(rest)),
        Some("floors") => done(crate::floor::against::check_floors(rest)),
        _ => todo!("W4"),
    }
}

fn done(well: bool) {
    if !well {
        std::process::exit(1);
    }
}

/// A game between two seats of a bot, whose moves are random here.
fn game(deal: u64, bot: &str) -> AkyGame {
    let mut g = AkyGame::new(2, deal);
    (0..2).for_each(|s| g.set_mode(s, AkyGame::bot_mode(bot)));
    g
}

/// `Err` with the first few of the differences.
fn same(what: &str, at: usize, diff: Vec<String>) -> Result<(), String> {
    if diff.is_empty() {
        return Ok(());
    }
    Err(format!("decision {at}: {what}\n  {}", diff[..diff.len().min(8)].join("\n  ")))
}

/// A random option of those left; their ids.
fn some(g: &AkyGame, rng: &mut SmallRng) -> u16 {
    let mut legal = Vec::new();
    g.legal(&mut legal);
    legal[rng.gen_range(0..legal.len())]
}

/// One random game played twice at once, the second changed for a copy of itself now
/// and then, and then from its action ids alone: the same decisions with the same
/// inputs, to the order of the sparse ids, and the same end. A clean game leaves no
/// note. Returns the number of decisions.
pub fn replay(deal: u64, bot: &str) -> Result<usize, String> {
    let mut rng = SmallRng::seed_from_u64(deal);
    let (mut g, mut again) = (game(deal, bot), game(deal, bot));
    let mut actions = Vec::new();
    while let Some(seat) = g.to_move() {
        if again.to_move() != Some(seat) {
            return Err(format!("decision {}: another seat", actions.len()));
        }
        same("another game from the same seed and actions", actions.len(), Inputs::of(g.decision()).diff(&Inputs::of(again.decision()), true))?;
        if rng.gen_bool(0.1) {
            again = again.clone();
        }
        let a = some(&g, &mut rng);
        (g.apply(a), again.apply(a));
        actions.push(a);
    }
    let mut blind = game(deal, bot);
    for (k, &a) in actions.iter().enumerate() {
        blind.to_move().ok_or_else(|| format!("from the actions the game ends at decision {k} of {}", actions.len()))?;
        blind.apply(a);
    }
    for (other, how) in [(&mut again, "beside it"), (&mut blind, "from its actions")] {
        if other.to_move().is_some() || other.stats() != g.stats() {
            return Err(format!("played {how} it ends otherwise: {:?} | {:?}", g.stats(), other.stats()));
        }
    }
    match g.take_notes().as_slice() {
        [] => Ok(actions.len()),
        notes => Err(format!("notes: {notes:?}")),
    }
}

/// What the leak check has looked at, over all its games.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Leaks {
    pub decisions: usize,
    /// Worlds looked at, and those in which the hidden cards (as the critic sees
    /// them) were others than in the game.
    pub worlds: usize,
    pub changed: usize,
    /// Worlds that couldn't be dealt: they show nothing.
    pub undealt: usize,
    /// Worlds played on in, and decisions made there.
    pub played: usize,
    pub played_decisions: usize,
}

impl Leaks {
    /// A check in which nothing hidden ever changed finds no leak, whatever leaks.
    pub fn proves_something(&self) -> Result<(), String> {
        if self.worlds > 0 && self.changed * 5 >= self.worlds && self.played > 0 && self.undealt * 100 <= self.worlds {
            return Ok(());
        }
        Err(format!("the check itself is weak: hidden cards must change in a fifth of the worlds, some must be played on in, under 1% undealt: {self:?}"))
    }
}

/// One random game. At every decision:
///
/// 1. The decision made once more from the engine is the one the game holds.
/// 2. In a world with other hidden cards the decision made anew from that world's
///    engine (options and moves, view, ids, every byte the net sees, the floor's
///    verdict) is the same; only the critic's inputs may differ. The pending decision
///    of a world is a copy, so comparing that alone would find nothing.
/// 3. Now and then the world is played on for up to 20 decisions, each of them again
///    the one its engine gives, without trouble.
pub fn leaks(deal: u64, bot: &str, seen: &mut Leaks) -> Result<(), String> {
    let mut rng = SmallRng::seed_from_u64(deal);
    let mut g = game(deal, bot);
    let moves = |g: &AkyGame| g.with_layer(|l| if g.decision().step.is_some() { Vec::new() } else { l.options().to_vec() });
    let mut k = 0;
    while let Some(seat) = g.to_move() {
        let now = Inputs::of(g.decision());
        same("read again, the game's own decision is another", k, now.diff(&Inputs::of(&g.reread()), true))?;
        let mut world = g.determinize(seat, &mut rng);
        seen.decisions += 1;
        if world.mover().is_none() {
            seen.undealt += 1;
        } else {
            let there = Inputs::of(&world.reread());
            same("something hidden shows (game | world)", k, now.diff(&there, false))?;
            same("the copied decision isn't the world's own", k, there.diff(&Inputs::of(world.decision()), true))?;
            if moves(&g) != moves(&world) {
                return Err(format!("decision {k}: an option is taken by another move in the world: {:?} | {:?}", moves(&g), moves(&world)));
            }
            seen.worlds += 1;
            seen.changed += usize::from((&now.hidden, &now.hidden_sparse) != (&there.hidden, &there.hidden_sparse));
            if rng.gen_bool(0.05) {
                seen.played += 1;
                for _ in 0..20 {
                    if world.to_move().is_none() {
                        break;
                    }
                    same("played on in the world: read again it is another", k, Inputs::of(world.decision()).diff(&Inputs::of(&world.reread()), true))?;
                    let a = some(&world, &mut rng);
                    world.apply(a);
                    seen.played_decisions += 1;
                }
                let notes = world.take_notes();
                if !notes.is_empty() {
                    return Err(format!("decision {k}: played on in the world: {notes:?}"));
                }
            }
        }
        let a = some(&g, &mut rng);
        g.apply(a);
        k += 1;
    }
    match g.take_notes().into_iter().filter(|n| !n.contains("\"undealt\"")).collect::<Vec<_>>() {
        notes if notes.is_empty() => Ok(()),
        notes => Err(format!("notes: {notes:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leak_check_that_changes_nothing_fails() {
        let good = Leaks { decisions: 100, worlds: 100, changed: 90, undealt: 0, played: 5, played_decisions: 60 };
        assert_eq!(good.proves_something(), Ok(()));
        for weak in [Leaks { changed: 0, ..good.clone() }, Leaks { undealt: 50, ..good.clone() }, Leaks { played: 0, ..good.clone() }, Leaks::default()] {
            assert!(weak.proves_something().is_err(), "{weak:?}");
        }
    }
}
