//! The one door to our patches of Antikythera (reading notes, `patches.md`).
//! Every module calls the engine's patched parts through here, so that a change
//! of the patches is a change of this file alone. Calls that exist in the
//! unpatched engine (`Engine::step`, `current`, `GameState`'s fields) are used
//! directly, and so are the types of the patches, passed on here by name.
//!
//! Everything is in the checkout but [`deal`]: it ends in [`missing`], which names
//! the patch. Nothing falls back to something else in its place.
//!
//! What a look-ahead copy is: a plain `engine.clone()`. It never carries the
//! state at the question, which `shown_state` makes only when asked for it.

use std::sync::Arc;

use antikythera_core::card::CardPool;
use antikythera_core::decision::StepResult;
use antikythera_core::engine::{Engine, EngineOptions, GameConfig, Setup};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{GameState, Target};

pub use antikythera_core::engine::{AttackBars, BlockDemands, DamageQuestion, DeclareError};
pub use antikythera_core::ids::Serial;
pub use antikythera_core::state::Unforeseen;

fn missing(patch: &str) -> ! {
    unimplemented!("this checkout of Antikythera has no {patch} yet (notes/patches.md)")
}

/// An engine as this crate always starts them: `starter` takes the first turn;
/// attacks, blocks and damage aren't listed (`lazy_combat`). `config.logging`
/// must be false.
pub fn start(pool: Arc<CardPool>, config: &GameConfig, starter: PlayerId) -> Engine {
    debug_assert!(!config.logging);
    Engine::new_with(pool, config, &EngineOptions { starting_player: Some(starter), lazy_combat: true })
}

/// The same from a position; `setup.active_player` starts.
pub fn start_from(pool: Arc<CardPool>, setup: &Setup) -> Engine {
    debug_assert!(!setup.logging);
    Engine::from_setup_with(pool, setup, &EngineOptions { starting_player: None, lazy_combat: true })
}

/// What the players see now: read everything from this, never step from it.
/// At a question raised while something resolves, that something is still on
/// `stack` here (phase has taken it off: leave [`resolving`] out).
pub fn shown(engine: &Engine) -> &GameState {
    engine.shown_state()
}

/// The spell or ability whose resolution asks the open question, as an entry of
/// `shown(engine).stack`; None for a question that isn't part of a resolution:
/// priority, targets, costs, combat, but also a legend rule or a replacement
/// that comes up once the resolution is done, or before it began.
pub fn resolving(engine: &Engine) -> Option<ObjId> {
    if !engine.mid_decision() {
        return None;
    }
    // `state` is from before the action, `shown` from the middle of it.
    let (before, now) = (engine.state(), engine.shown_state());
    if now.resolutions_this_turn <= before.resolutions_this_turn {
        return None;
    }
    // One action resolves one thing: what was on top. Once it is done it has left.
    let top = serial(before, *before.stack.last()?)?;
    now.stack.iter().copied().rev().find(|&id| serial(now, id) == Some(top))
}

/// The number of a live object, or of one that left this turn.
pub fn serial(state: &GameState, id: ObjId) -> Option<Serial> {
    state.serial(id)
}

/// The card's object now, whatever zone it is in. Walks all objects: not once
/// per card in a loop.
pub fn by_serial(state: &GameState, serial: Serial) -> Option<ObjId> {
    state.by_serial(serial)
}

/// A copy in which everything hidden from `viewer`, who has to decide, is dealt
/// anew from `seed`. It asks the same question, and option k means the same as
/// option k of `engine`; a library search too. At a question in the middle of an
/// action its `state()` is still the true one: read [`shown`]. `Err`: no dealt world
/// is sure to lead to this question.
///
/// **The world must depend on nothing but what `viewer` knows and `seed`**: the
/// unknown cards are put into an order that doesn't depend on where they really lie
/// (by card, then serial) before they are shuffled. So a dealt world dealt
/// again with a seed is the original dealt with that seed (test
/// `a_world_tells_nothing_of_the_true_one` in `tests/layer.rs`). Else the floor,
/// which looks ahead in these worlds, would judge by the true cards.
pub fn deal(engine: &Engine, viewer: PlayerId, seed: u64) -> Result<Engine, String> {
    let _ = (engine, viewer, seed);
    missing("Engine::deal")
}

/// Why a creature can't attack; `rule` is `Obj::pinned`.
pub fn attack_bars(state: &GameState, id: ObjId) -> AttackBars {
    state.attack_bars(id)
}

/// Everything counted: untapped, not sick, the rules, something to attack.
pub fn can_attack(state: &GameState, id: ObjId) -> bool {
    state.can_attack_now(id)
}

/// The player first, then planeswalkers, then battles.
pub fn attack_targets(state: &GameState, id: ObjId) -> Vec<Target> {
    state.attack_targets(id)
}

/// By the rules of the pair and the blocker's own; tapping ignored.
pub fn can_block_pair(state: &GameState, blocker: ObjId, attacker: ObjId) -> bool {
    state.can_block_pair(blocker, attacker)
}

/// Untapped (or allowed to block tapped), and no rule of its own against blocking.
pub fn can_block(state: &GameState, id: ObjId) -> bool {
    state.can_block_now(id)
}

pub fn min_blockers(state: &GameState, attacker: ObjId) -> usize {
    state.min_blockers(attacker)
}

/// At most so many may block it; None: any number.
pub fn max_blockers(state: &GameState, attacker: ObjId) -> Option<usize> {
    state.max_blockers(attacker)
}

/// How many attackers it may block at once; `usize::MAX`: any number.
pub fn block_capacity(state: &GameState, blocker: ObjId) -> usize {
    state.block_capacity(blocker)
}

/// Creatures of the active player that must attack if able.
pub fn must_attack(state: &GameState) -> Vec<ObjId> {
    state.must_attack()
}

/// What the rules ask of the blocks (CR 509.1c).
pub fn block_demands(state: &GameState) -> BlockDemands {
    state.block_demands_now()
}

/// Generic mana to pay for a declaration; paid by declaring.
pub fn attack_tax(state: &GameState, attacks: &[(ObjId, Target)]) -> u32 {
    state.attack_tax(attacks)
}

/// The same for blocks, as (blocker, attacker).
pub fn block_tax(state: &GameState, blocks: &[(ObjId, ObjId)]) -> u32 {
    state.block_tax(blocks)
}

/// The damage to be split at an open `AssignCombatDamage`.
pub fn damage_question(state: &GameState) -> Option<DamageQuestion> {
    state.damage_question()
}

/// Declares the attack asked for. An illegal one changes nothing and says why.
pub fn declare_attackers(engine: &mut Engine, attacks: &[(ObjId, Target)]) -> Result<(), DeclareError> {
    engine.declare_attackers(attacks).map(|_| ())
}

/// The same test, nothing done.
pub fn check_attackers(engine: &Engine, attacks: &[(ObjId, Target)]) -> Result<(), DeclareError> {
    engine.check_attackers(attacks)
}

/// Blocks as (blocker, attacker).
pub fn declare_blockers(engine: &mut Engine, blocks: &[(ObjId, ObjId)]) -> Result<(), DeclareError> {
    engine.declare_blockers(blocks).map(|_| ())
}

pub fn check_blockers(engine: &Engine, blocks: &[(ObjId, ObjId)]) -> Result<(), DeclareError> {
    engine.check_blockers(blocks)
}

pub fn assign_damage(engine: &mut Engine, split: &[(Target, u32)]) -> Result<(), DeclareError> {
    engine.assign_damage(split).map(|_| ())
}

pub fn check_damage(engine: &Engine, split: &[(Target, u32)]) -> Result<(), DeclareError> {
    engine.check_damage(split)
}

/// Questions the engine didn't foresee and answers it couldn't use. Expected 0
/// for ever; every game reports it.
pub fn unforeseen(engine: &Engine) -> &Unforeseen {
    engine.unforeseen()
}

/// The seat to decide, None once the game is over. Where one player decides for
/// another it is the one who decides.
pub fn seat(engine: &Engine) -> Option<u8> {
    match engine.current() {
        StepResult::Decision(d) => Some(d.player.0),
        StepResult::Over(_) => None,
    }
}

const _: () = {
    const fn send<T: Send>() {}
    send::<Engine>()
};

/// The patches as this crate relies on them, on the real engine. They need
/// neither data nor any other part of the crate.
#[cfg(test)]
pub(crate) mod tests {
    use std::sync::OnceLock;

    use antikythera_core::decision::{Choice, Decision, DecisionKind};
    use antikythera_core::engine::{PlayerSetup, SetupPermanent};
    use antikythera_core::turn::Step;

    use super::*;

    pub(crate) fn pool() -> Arc<CardPool> {
        static POOL: OnceLock<Arc<CardPool>> = OnceLock::new();
        POOL.get_or_init(|| Arc::new(antikythera_dsl::builtin_pool())).clone()
    }

    /// A side: hand, battlefield, library (bottom first; ten Wastes under it).
    fn side(hand: &[&str], field: &[&str], library: &[&str]) -> PlayerSetup {
        let pool = pool();
        let card = |n: &&str| pool.lookup(n).unwrap_or_else(|| panic!("no card {n}"));
        PlayerSetup {
            life: 20,
            hand: hand.iter().map(card).collect(),
            battlefield: field.iter().map(card).map(SetupPermanent::new).collect(),
            library: std::iter::repeat_n(&"Wastes", 10).chain(library).map(card).collect(),
            ..PlayerSetup::default()
        }
    }

    fn at(me: PlayerSetup, opp: PlayerSetup) -> Engine {
        let setup = Setup {
            players: vec![me, opp], turn_number: 5, active_player: PlayerId(0), step: Step::PrecombatMain, seed: 1, logging: false, opening_hand: false,
        };
        start_from(pool(), &setup)
    }

    /// Any position at an ordinary question.
    pub(crate) fn bare() -> Engine {
        at(side(&["Shock"], &["Mountain"], &[]), side(&[], &["Forest"], &[]))
    }

    fn open(e: &Engine) -> &Decision {
        match e.current() {
            StepResult::Decision(d) => d,
            StepResult::Over(r) => panic!("the game is over: {r:?}"),
        }
    }

    /// Takes the first option that fits.
    fn take(e: &mut Engine, what: impl Fn(&Choice) -> bool) {
        let d = open(e);
        let k = d.options.iter().position(what).unwrap_or_else(|| panic!("{:?}: not among {:?}", d.kind, d.options));
        e.step(k as u32).expect("an offered option");
    }

    /// Passes until a question that isn't priority.
    fn pass_on(e: &mut Engine) {
        for _ in 0..50 {
            if open(e).kind != DecisionKind::PriorityAction {
                return;
            }
            take(e, |c| *c == Choice::Pass);
        }
        panic!("50 passes and no question");
    }

    fn named(s: &GameState, name: &str) -> ObjId {
        *s.battlefield.iter().find(|&&id| s.name_of(id) == name).unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn the_starter_is_given_and_changes_no_card() {
        let pool = pool();
        let deck: Vec<_> = ["Forest", "Shock", "Island"].iter().cycle().take(40).map(|n| pool.lookup(n).expect("a card")).collect();
        let config = GameConfig { decks: vec![deck.clone(), deck], starting_life: 20, seed: 9, logging: false, sideboards: Vec::new() };
        let hands = |e: &Engine| e.state().players.iter().map(|p| p.hand.iter().map(|&id| e.state().objects[id].card.0).collect::<Vec<_>>()).collect::<Vec<_>>();
        let (a, b) = (start(pool.clone(), &config, PlayerId(0)), start(pool.clone(), &config, PlayerId(1)));
        assert_eq!((seat(&a), seat(&b)), (Some(0), Some(1)));
        assert_eq!(hands(&a), hands(&b));
    }

    #[test]
    fn a_number_follows_its_card() {
        let mut e = at(side(&["Shock"], &["Mountain"], &[]), side(&[], &["Runeclaw Bear"], &[]));
        let card = e.state().players[0].hand[0];
        let n = serial(e.state(), card).expect("a number");
        take(&mut e, |c| matches!(c, Choice::Cast(_)));
        take(&mut e, |c| matches!(c, Choice::Target(Target::Player(PlayerId(1)))));
        let on_stack = *e.state().stack.last().expect("the spell");
        assert_eq!(serial(e.state(), on_stack), Some(n));
        (0..2).for_each(|_| take(&mut e, |c| *c == Choice::Pass));
        let id = by_serial(e.state(), n).expect("still there");
        assert_eq!(e.state().players[0].graveyard, [id]);
    }

    /// Attack, block and damage: nothing is listed, whole declarations are taken,
    /// and an illegal one changes nothing.
    #[test]
    fn combat_is_declared_whole() {
        let mut e = at(side(&[], &["Crypt Feaster", "Craw Wurm"], &[]), side(&[], &["Runeclaw Bear", "Llanowar Elves", "Healer's Hawk"], &[]));
        pass_on(&mut e);
        assert_eq!((open(&e).kind, open(&e).options.len()), (DecisionKind::DeclareAttackers, 0));
        let s = shown(&e);
        let (feaster, wurm) = (named(s, "Crypt Feaster"), named(s, "Craw Wurm"));
        assert!(attack_bars(s, feaster).none() && can_attack(s, wurm));
        let you = Target::Player(PlayerId(1));
        assert_eq!((attack_targets(s, wurm), attack_tax(s, &[(wurm, you)])), (vec![you], 0));
        assert_eq!((min_blockers(s, feaster), min_blockers(s, wurm), max_blockers(s, wurm)), (2, 1, None));
        assert!(must_attack(s).is_empty());
        declare_attackers(&mut e, &[(feaster, you), (wurm, you)]).expect("a legal attack");
        pass_on(&mut e);
        assert_eq!((open(&e).kind, seat(&e)), (DecisionKind::DeclareBlockers, Some(1)));
        let s = shown(&e);
        let (bear, elf, hawk) = (named(s, "Runeclaw Bear"), named(s, "Llanowar Elves"), named(s, "Healer's Hawk"));
        assert!(can_block(s, hawk) && can_block_pair(s, hawk, wurm) && block_capacity(s, bear) == 1 && block_demands(s).is_empty());
        assert!(matches!(check_blockers(&e, &[(bear, feaster)]), Err(DeclareError::WrongNumber { blockers: 1, .. })));
        assert!(declare_blockers(&mut e, &[(bear, feaster)]).is_err() && open(&e).kind == DecisionKind::DeclareBlockers);
        declare_blockers(&mut e, &[(bear, wurm), (elf, wurm), (hawk, wurm)]).expect("legal blocks");
        pass_on(&mut e);
        let q = damage_question(shown(&e)).expect("damage to split");
        assert_eq!((q.source, q.power, q.slots.len(), q.through), (wurm, 6, 3, None));
        assert!(check_damage(&e, &[(Target::Object(bear), 7)]).is_err());
        assign_damage(&mut e, &[(Target::Object(bear), 2), (Target::Object(elf), 1), (Target::Object(hawk), 3)]).expect("a split");
        assert_eq!(shown(&e).battlefield.iter().filter(|&&id| shown(&e).objects[id].controller == PlayerId(1)).count(), 0);
        assert_eq!(*unforeseen(&e), Unforeseen::default());
    }

    /// Campus Guide's trigger searches: the search is part of a resolution, and
    /// the trigger is what resolves.
    #[test]
    fn what_resolves_is_known_at_its_question() {
        let mut e = at(side(&["Campus Guide"], &["Forest", "Forest"], &["Island"]), side(&[], &["Forest"], &[]));
        take(&mut e, |c| matches!(c, Choice::Cast(_)));
        assert_eq!(resolving(&e), None);
        pass_on(&mut e);
        assert!(e.mid_decision(), "{:?}", open(&e).kind);
        let r = resolving(&e).expect("the trigger resolves");
        assert_eq!(shown(&e).stack, [r]);
    }

    /// A second Alesha: the legend rule asks after the spell has resolved.
    #[test]
    fn a_legend_rule_is_no_resolution() {
        let mut e = at(side(&["Alesha, Who Laughs at Fate"], &["Swamp", "Mountain", "Swamp", "Alesha, Who Laughs at Fate"], &[]), side(&[], &["Forest"], &[]));
        take(&mut e, |c| matches!(c, Choice::Cast(_)));
        pass_on(&mut e);
        assert_eq!(open(&e).kind, DecisionKind::LegendRule);
        assert_eq!(resolving(&e), None);
        assert!(shown(&e).stack.is_empty());
    }

    /// "As this enters, choose": asked while the spell resolves.
    #[test]
    fn a_choice_on_entering_is_part_of_the_resolution() {
        let mut e = at(side(&["Heraldic Banner"], &["Forest", "Forest", "Forest"], &[]), side(&[], &["Forest"], &[]));
        take(&mut e, |c| matches!(c, Choice::Cast(_)));
        pass_on(&mut e);
        assert_eq!(open(&e).kind, DecisionKind::ChooseColor);
        let r = resolving(&e).expect("the spell resolves");
        assert_eq!(shown(&e).name_of(r), "Heraldic Banner");
    }
}
