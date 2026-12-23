//! Which options are a sure loss: `mtg_ai::doom` on this engine (floor.md 5,
//! combat.md 7). The seat may do anything legal, the opponent only passes, and
//! what their cards make them choose has to kill whichever way it goes. Whatever
//! isn't looked at to the end counts as "may live", so a mistake here must
//! always be on that side.
//!
//! - Per option and world 400 questions, depth 24, 64 rounds; the option must be
//!   dead in the world of the decision and in 2 more.
//! - Only at an attack on `me` whose damage may still come, or with something of
//!   the opponent's on the stack (what is resolving doesn't count); at priority or
//!   a block only if doing nothing at all loses (96 steps).
//! - The danger is over at the first priority with an empty stack and no such attack:
//!   whoever is alive there may live. That is why a look-ahead copy asks at every
//!   priority, also where only passing is possible (`Layer::look_ahead`).
//! - If every option is dead, none is called so.
//!
//! Where phase's differs (each on the safe side):
//!
//! - Mana abilities that cost more than tapping are tried as well
//!   (`AbilityInfo::costly_mana`), which phase doesn't: stricter.
//! - Payments and ways to cast: every one is looked at, any that may live makes the
//!   option live. phase calls such an option alive without looking, so it says "dead"
//!   less often there.
//! - The order of my own triggers: every one is looked at; phase calls it alive.
//! - Damage splits of the opponent: only phase's own and the one with the most
//!   damage to me; if either lets me live, I may live. (Another one that spares me isn't
//!   looked for, nor on phase: the opponent would have to choose not to win.)
//! - May live, without a look: a creature of mine that can block several
//!   (`eng::block_capacity` above 1), a block that costs mana (`Layer::declare` never
//!   pays), and an X whose list ends at the engine's 30.
//! - May live: a line on which a library was looked at or moved, or something was left to
//!   chance. In another world the card drawn saves me; the other worlds make that likely
//!   to show, not certain.
//! - No blocks at all, where the rules force one (must block): that isn't doing
//!   nothing, so nothing is called dead, as on phase.

use antikythera_core::decision::{Choice, StepResult};
use antikythera_core::ids::PlayerId;
use antikythera_core::state::{GameState, Target};
use antikythera_core::turn::Step as EngineStep;
use mtg_ai::combat::Declaration;

use super::{lookahead, Trouble};
use crate::layer::{Layer, Move, Status};
use crate::view::{Step, View};
use crate::waiting::Waiting;
use crate::{cards, differences, eng, from_aky, steps};

/// Questions answered per option and world.
const BUDGET: u32 = 400;
/// Other deals of the hidden cards a loss has to hold in, besides the first: a card
/// drawn on the way might save the seat.
const WORLDS: u64 = 2;
const DEPTH: u32 = 24;
const ROUNDS: u32 = 64;
const IDLE_ROUNDS: u32 = 96;
/// Steps of the engine along one line: never met, there to end a runaway.
const STEPS: u32 = 20_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fate {
    Dead,
    May,
}

/// Whether anything could be a sure loss at all: an attack on the seat whose damage
/// may still come (with first strike it comes twice, CR 510.4), or something of the
/// opponent's on the stack.
pub fn threatened(view: &View) -> bool {
    let fight = matches!(view.step, Step::DeclareAttackers | Step::DeclareBlockers | Step::CombatDamage);
    let attacked = fight && !view.my_turn() && view.attackers().iter().any(|a| a.at.is_none());
    attacked || view.stack.iter().any(|e| e.controller != view.me)
}

/// The same attack, on the engine's state.
fn attacked(s: &GameState, me: u8) -> bool {
    let fight = matches!(s.step, EngineStep::DeclareAttackers | EngineStep::DeclareBlockers | EngineStep::FirstStrikeDamage | EngineStep::CombatDamage);
    fight && s.combat.iter().flat_map(|c| &c.attackers).any(|a| a.attacking == Target::Player(PlayerId(me)))
}

/// Per option (of the question, or of `step` of my block) whether it is a sure loss.
/// `world`: the world of the decision, `more(k)` another one, each made by
/// `Layer::deal`; if one can't be dealt no option is called dead. If all are lost, none
/// is: there is nothing left to choose between.
pub fn doomed(world: &Layer, more: &mut dyn FnMut(u64, &mut Trouble) -> Option<Layer>, view: &View, step: Option<&Declaration>, trouble: &mut Trouble) -> Vec<bool> {
    let out = lost(world, more, view, step, (BUDGET, false), trouble);
    if out.contains(&false) { out } else { vec![false; out.len()] }
}

/// [`doomed`] before that last word: all true where every option loses. `budget`:
/// questions per option and world; `lucky`: a line with chance in it that loses in the worlds
/// looked at is lost, too, as on phase. (The tests ask with more of the first and with the
/// second, to tell what each hides.)
pub fn lost(world: &Layer, more: &mut dyn FnMut(u64, &mut Trouble) -> Option<Layer>, view: &View, step: Option<&Declaration>, (budget, lucky): (u32, bool), trouble: &mut Trouble) -> Vec<bool> {
    let me = view.me;
    let n = step.map_or(world.options().len(), |d| d.options().len());
    let none = vec![false; n];
    if !threatened(view) {
        return none;
    }
    // In the middle of a cast or choice doing nothing isn't an option to try.
    if matches!(view.ask.waiting, Waiting::Priority | Waiting::DeclareBlockers) && !idle_loses(world, me, lucky, trouble) {
        return none;
    }
    let dead = |world: &Layer, k: usize, trouble: &mut Trouble| {
        let (mut w, start) = (Walk { me, was: (!lucky).then(|| eng::shown(&world.engine)), left: budget, trouble }, world.look_ahead());
        let fate = match step {
            Some(d) if blocks_unasked(start.engine.state(), me) || !d.is_block() => Fate::May,
            Some(d) => w.block(&start, d, k, 0),
            None => w.after(&start, &world.options()[k].mv, 0),
        };
        fate == Fate::Dead
    };
    let mut out: Vec<bool> = (0..n).map(|k| dead(world, k, trouble)).collect();
    for w in 0..WORLDS {
        if !out.contains(&true) || !out.contains(&false) {
            break;
        }
        let Some(world) = more(w, trouble) else { return none };
        for (k, x) in out.iter_mut().enumerate().filter(|(_, x)| **x) {
            *x = dead(&world, k, trouble);
        }
    }
    out
}

/// Goes on to the next question. `Err`: the line ends here, with this fate. `was`: the
/// game before it, where chance on the way makes a loss an unsure one.
fn settle(l: &mut Layer, me: u8, was: Option<&GameState>, trouble: &mut Trouble) -> Result<u8, Fate> {
    match l.settle(STEPS) {
        Status::Over(winner) => Err(if winner.is_some_and(|w| w != me) && !was.is_some_and(|was| lookahead::chance(was, l.engine.state())) { Fate::Dead } else { Fate::May }),
        // A line with more tokens than a game may have: nobody knows how it ends.
        Status::TooMany => Err(Fate::May),
        Status::TooLong => {
            trouble.add("doom: a line without end");
            Err(Fate::May)
        }
        Status::Ask(seat) => {
            let s = l.engine.state();
            let over = l.waiting() == Waiting::Priority && s.stack.is_empty() && !attacked(s, me);
            if over { Err(Fate::May) } else { Ok(seat) }
        }
    }
}

fn take(l: &mut Layer, mv: &Move, trouble: &mut Trouble) -> bool {
    l.take(mv).map_err(|why| trouble.add(format!("step refused: {why}"))).is_ok()
}

/// The engine's option a move stands for, where it is a single one.
fn choice<'a>(l: &'a Layer, mv: &Move) -> Option<&'a Choice> {
    match (mv, l.engine.current()) {
        (Move::Engine(k), StepResult::Decision(d)) => d.options.get(*k as usize),
        _ => None,
    }
}

/// The largest X the engine lists: there may be more. (The list needn't begin at 0, so
/// its length doesn't tell.)
fn at_the_end(c: &Choice) -> bool {
    matches!(c, Choice::X(n) if *n >= differences::MOST_X)
}

/// What the open question can be answered with, but for damage splits: those only as
/// phase's own and the one that hits me hardest.
fn answers(l: &Layer, me: u8) -> Vec<Move> {
    let mut all = l.moves();
    if l.waiting() == Waiting::AssignCombatDamage && all.len() > 1 {
        let hit = |m: &Move| match m {
            Move::Damage(to) => to.iter().filter(|(t, _)| *t == Target::Player(PlayerId(me))).map(|x| x.1).sum(),
            _ => 0,
        };
        let most = (0..all.len()).rev().max_by_key(|&i| hit(&all[i])).unwrap_or(0);
        all = if most == 0 { vec![all.swap_remove(0)] } else { vec![all[0].clone(), all[most].clone()] };
    }
    all
}

/// Mana abilities that cost more than tapping, as moves: `Layer::moves` leaves out
/// every mana ability, but sacrificing a creature for mana may save me.
fn costly_mana(l: &Layer) -> Vec<Move> {
    let StepResult::Decision(d) = l.engine.current() else { return Vec::new() };
    let costly = |c: &Choice| match c {
        Choice::Activate { ability, .. } => cards::cards().ability(*ability).costly_mana,
        _ => false,
    };
    (0..).zip(&d.options).filter(|(_, c)| costly(c)).map(|(k, _)| Move::Engine(k)).collect()
}

/// Blocks a [`Declaration`] doesn't ask about: a creature of mine that may block more
/// than one attacker (CR 509.1b), or a block that costs mana.
fn blocks_unasked(s: &GameState, me: u8) -> bool {
    let mine = || s.battlefield.iter().copied().filter(|&id| s.objects[id].controller == PlayerId(me));
    let creature = |id| s.characteristics(id).is_some_and(|c| c.types.contains(antikythera_core::card::CardType::Creature));
    mine().filter(|&id| creature(id)).any(|b| eng::block_capacity(s, b) > 1 || s.combat.iter().flat_map(|c| &c.attackers).any(|a| eng::block_tax(s, &[(b, a.id)]) > 0))
}

/// Whether doing nothing at all loses: no spells, no blocks. Cheap, and rarely so; if
/// it doesn't, no option is worth a closer look.
fn idle_loses(world: &Layer, me: u8, lucky: bool, trouble: &mut Trouble) -> bool {
    let mut l = world.look_ahead();
    for _ in 0..IDLE_ROUNDS {
        let seat = match settle(&mut l, me, (!lucky).then(|| eng::shown(&world.engine)), trouble) {
            Ok(seat) => seat,
            Err(fate) => return fate == Fate::Dead,
        };
        let mv = match l.waiting() {
            Waiting::Priority => l.moves().into_iter().find(|m| choice(&l, m) == Some(&Choice::Pass)),
            // Where a creature must block, no blocks isn't an answer.
            Waiting::DeclareBlockers if seat == me => l.complete(&[], &[]).ok().filter(|m| matches!(m, Move::Block(b) if b.is_empty())),
            // Nothing is on the way yet that only this choice could stop.
            _ => answers(&l, me).into_iter().next(),
        };
        let Some(mv) = mv else { return false };
        if !take(&mut l, &mv, trouble) {
            return false;
        }
    }
    false
}

struct Walk<'a> {
    me: u8,
    /// The game at the question judged ([`settle`]).
    was: Option<&'a GameState>,
    left: u32,
    trouble: &'a mut Trouble,
}

impl Walk<'_> {
    fn after(&mut self, l: &Layer, mv: &Move, depth: u32) -> Fate {
        if self.left == 0 {
            return Fate::May;
        }
        self.left -= 1;
        let mut next = l.clone();
        // Options are legal: a refusal is a fault of ours, and proves nothing.
        if take(&mut next, mv, self.trouble) { self.fate(next, depth + 1) } else { Fate::May }
    }

    /// Dead if every line from here is.
    fn fate(&mut self, mut l: Layer, depth: u32) -> Fate {
        for _ in 0..ROUNDS {
            let seat = match settle(&mut l, self.me, self.was, self.trouble) {
                Ok(seat) => seat,
                Err(fate) => return fate,
            };
            if depth > DEPTH || self.left == 0 {
                return Fate::May;
            }
            let (mine, waiting) = (seat == self.me, l.waiting());
            let options = answers(&l, self.me);
            match waiting {
                Waiting::Priority => {
                    let Some(at) = options.iter().position(|m| choice(&l, m) == Some(&Choice::Pass)) else {
                        self.trouble.add("doom: priority without a pass");
                        return Fate::May;
                    };
                    if mine {
                        let mana = costly_mana(&l);
                        let acts = options.iter().enumerate().filter(|(k, _)| *k != at).map(|(_, m)| m).chain(&mana);
                        for m in acts {
                            if self.after(&l, m, depth) == Fate::May {
                                return Fate::May;
                            }
                        }
                    }
                    if !take(&mut l, &options[at], self.trouble) {
                        return Fate::May;
                    }
                }
                Waiting::DeclareBlockers if mine => return self.declare(&l, depth),
                _ => {
                    // The answers to my own questions of other kinds may be incomplete on
                    // phase; the same list here, and what only this engine asks.
                    let known = matches!(
                        waiting,
                        Waiting::TargetSelection
                            | Waiting::TriggerTargetSelection
                            | Waiting::ModeChoice
                            | Waiting::AbilityModeChoice
                            | Waiting::ChooseXValue
                            | Waiting::OptionalCostChoice
                            | Waiting::OptionalEffectChoice
                            // Which of my triggers comes first: asked for equal ones too
                            // (two creatures die together), which phase doesn't.
                            | Waiting::OrderTriggers
                    ) || l.memory.paying.is_some()
                        || l.memory.casting.is_some();
                    let cut = options.iter().any(|m| choice(&l, m).is_some_and(at_the_end));
                    if options.is_empty() || mine && (!known || cut) {
                        return Fate::May;
                    }
                    // Theirs too: a choice of theirs that spares me may be the one they make.
                    let all_dead = options.iter().all(|m| self.after(&l, m, depth) == Fate::Dead);
                    return if all_dead { Fate::Dead } else { Fate::May };
                }
            }
        }
        Fate::May
    }

    /// My block, met on the way.
    fn declare(&mut self, l: &Layer, depth: u32) -> Fate {
        if blocks_unasked(l.engine.state(), self.me) {
            return Fate::May;
        }
        let mut here = l.listing();
        if here.settle(STEPS) != Status::Ask(self.me) {
            self.trouble.add("doom: another question in the listing copy");
            return Fate::May;
        }
        match steps::start(&from_aky::view(&here, &Default::default())) {
            Some(d) => self.blocks(l, &d, depth),
            // Nobody has a choice, but the rules may block for me.
            None => self.declared(l, &[], depth),
        }
    }

    /// Over every way to go on with the blocks declared so far.
    fn blocks(&mut self, l: &Layer, d: &Declaration, depth: u32) -> Fate {
        let options = d.options();
        let mut order: Vec<usize> = (0..options.len()).collect();
        // Those that keep me alive by the numbers first: one is enough.
        order.sort_by_key(|&k| d.surely_dead(options[k]));
        if order.into_iter().any(|k| self.block(l, d, k, depth) == Fate::May) { Fate::May } else { Fate::Dead }
    }

    fn block(&mut self, l: &Layer, d: &Declaration, k: usize, depth: u32) -> Fate {
        if self.left == 0 {
            return Fate::May;
        }
        let mut next = d.clone();
        if next.choose(k) {
            return self.blocks(l, &next, depth);
        }
        self.declared(l, &steps::finished(&next).1, depth)
    }

    /// A finished block: one of the budget, like any other answer.
    fn declared(&mut self, l: &Layer, blocks: &[(crate::view::Id, crate::view::Id)], depth: u32) -> Fate {
        match l.complete(&[], blocks) {
            Ok(mv) => self.after(l, &mv, depth),
            Err(why) => {
                self.trouble.add(format!("step refused: {why}"));
                Fate::May
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_x_that_reaches_the_engines_end_may_go_on() {
        let cut = |list: std::ops::RangeInclusive<u32>| list.map(Choice::X).any(|c| at_the_end(&c));
        assert!(cut(0..=30) && cut(1..=30));
        assert!(!cut(0..=29) && !at_the_end(&Choice::Mode(30)));
    }
}
