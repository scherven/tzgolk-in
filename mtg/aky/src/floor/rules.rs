//! The rules themselves (`mtg_ai::floor::judge_inner` and what it calls): floor.md
//! 4 rule by rule, 1 for the verdict. Everything a rule needs is in the [`View`],
//! but for look-aheads, which play dealt worlds: those are behind [`Ahead`], so that
//! the rules can be shown to be phase's on phase's own look-aheads
//! (`floor/against.rs`, `tests/rules.rs`).

use std::panic::{catch_unwind, AssertUnwindSafe};

use mtg_ai::combat::Declaration;
use mtg_ai::floor::{combat_step, keeps, Effect, Outcome, Verdict, Why};

use super::{doom, lookahead, spent, Scene, Trouble};
use crate::act::{Act, Tgt};
use crate::layer::Layer;
use crate::speed::mix;
use crate::view::{Obj, Step, Types, View, Zone};
use crate::waiting::Waiting;

/// What the rules ask of the future. Option `i` is that of the view (or of the step).
pub trait Ahead {
    /// `lookahead::explore`, with the subject of [`Act::subject`].
    fn explore(&mut self, i: usize) -> Option<Outcome>;
    /// `lookahead::passing`; `pass` is the option.
    fn passing(&mut self, pass: usize) -> Option<f32>;
    /// `lookahead::wins_anyway`.
    fn wins_anyway(&mut self, i: usize) -> bool;
    /// `lookahead::wins_surely`. phase takes `wins_anyway` for certain.
    fn wins_surely(&mut self, i: usize) -> bool;
    /// Asked of an option that does nothing: whether a card it spends may be of use to me
    /// all the same (`spent.rs`). phase doesn't ask.
    fn of_use(&mut self, view: &View, i: usize) -> bool;
    /// `lookahead::castable_after`.
    fn castable_after(&mut self, land: usize) -> Option<usize>;
    /// `doom::doomed`, one per option.
    fn doomed(&mut self) -> Vec<bool>;
}

/// The verdict and what went wrong. In order:
///
/// - A step: `mtg_ai::floor::combat_step(d, by_numbers(..))`; when blocking and
///   it leans at all, options doom calls dead are struck (`Survive`).
/// - By `view.ask.waiting`: MulliganDecision; Priority; TargetSelection and
///   TriggerTargetSelection; up to 12 options of ModeChoice, AbilityModeChoice,
///   ChooseXValue, OptionalCostChoice, OptionalEffectChoice as targets are.
///   Everything else: no opinion.
/// - Then, unless forced: options doom calls dead are struck (`Loses`).
/// - If everything is struck, nothing is.
///
/// A world is dealt when the first rule needs one, once per decision, seed
/// `scene.seed`. (phase asks beforehand, `needs_world`; the verdict is the same.)
pub fn judge(scene: &Scene) -> (Verdict, Trouble) {
    let mut ahead = Worlds { scene, world: None, trouble: Trouble::default() };
    let v = decide(scene.view, scene.step, &mut ahead);
    (v, ahead.trouble)
}

/// Whether what option `i` spends for nothing may still be of use ([`Ahead::of_use`]), for
/// the checks: phase strikes such an option, we advise against it.
pub fn of_use(scene: &Scene, i: usize) -> bool {
    Worlds { scene, world: None, trouble: Trouble::default() }.of_use(scene.view, i)
}

/// The rules on a view, with the look-aheads of `ahead`.
pub fn decide(view: &View, step: Option<&Declaration>, ahead: &mut dyn Ahead) -> Verdict {
    let mut v = Verdict::default();
    let n = step.map_or(view.options.len(), |d| d.options().len());
    if n < 2 {
        return v;
    }
    if let Some(d) = step {
        let hit = if d.is_block() { view.me } else { view.opp() };
        combat_step(d, by_numbers(view, hit), &mut v);
        if d.is_block() && !v.leans.is_empty() {
            strike_all(&ahead.doomed(), Why::Survive, &mut v);
        }
    } else {
        match view.ask.waiting {
            Waiting::MulliganDecision => mulligan(view, &mut v),
            Waiting::Priority => priority(view, ahead, &mut v),
            Waiting::TargetSelection | Waiting::TriggerTargetSelection => targets(view, ahead, &mut v),
            // The other choices made while a spell is cast or resolves: the same
            // rules as for targets, where the options are few.
            Waiting::ModeChoice | Waiting::AbilityModeChoice | Waiting::ChooseXValue | Waiting::OptionalCostChoice | Waiting::OptionalEffectChoice if n <= 12 => {
                targets(view, ahead, &mut v)
            }
            _ => {}
        }
        // An option that loses whatever the opponent holds (they need only pass)
        // is never right while another may not.
        if v.forced.is_none() {
            strike_all(&ahead.doomed(), Why::Loses, &mut v);
        }
    }
    if v.forced.is_none() && v.struck.len() >= n {
        v.struck.clear();
    }
    v
}

fn strike_all(dead: &[bool], why: Why, v: &mut Verdict) {
    dead.iter().enumerate().filter(|(_, x)| **x).for_each(|(k, _)| v.strike(k, why));
}

fn mulligan(view: &View, v: &mut Verdict) {
    let place = |again| view.options.iter().position(|a| *a == Act::Mulligan { again });
    let (Some(keep), Some(again)) = (place(false), place(true)) else { return };
    let hand = || view.objs.iter().filter(|o| o.zone == Zone::Hand && o.owner == view.me);
    let lands = hand().filter(|o| o.is_land()).count();
    if keeps(hand().count(), view.ask.mulligans as usize, lands) {
        v.prefer(keep, view.options.len(), Why::Keep);
    } else {
        v.prefer(again, view.options.len(), Why::Mulligan);
    }
}

/// Whether what spells and abilities do is looked at: in an idle step only a win
/// could change the floor's play (it passes there), so only while the opponent is at
/// 10 life or less.
fn looks(view: &View) -> bool {
    !idle_step(view) || view.players[view.opp() as usize].life <= 10 || !view.options.contains(&Act::Pass)
}

fn priority(view: &View, ahead: &mut dyn Ahead, v: &mut Verdict) {
    let n = view.options.len();
    let acts = &view.options;
    let empty = view.stack.is_empty();
    let pass = acts.iter().position(|a| *a == Act::Pass);
    // Cards that are lands and nothing else: a spell with a land on its back
    // (CR 712.8) is no land drop missed.
    let land = |a: &Act| match a {
        Act::PlayLand(id) => view.obj(*id).filter(|o| o.is_land()),
        _ => None,
    };
    let lands: Vec<usize> = (0..n).filter(|&i| land(&acts[i]).is_some()).collect();
    let land_now = view.my_turn() && empty && view.step.is_main() && !lands.is_empty();

    // Passing is what a spell or ability must not fall below.
    let base = if empty { Some(board(view)) } else { pass.and_then(|p| ahead.passing(p)) };
    let mut outs: Vec<Option<Outcome>> = vec![None; n];
    if looks(view) {
        for i in (0..n).filter(|&i| acts[i].subject().is_some()) {
            outs[i] = ahead.explore(i);
        }
    }
    if let Some(i) = (0..n).find(|&i| outs[i].is_some_and(|o| o.wins) && ahead.wins_anyway(i)) {
        return wins(view, i, ahead, v);
    }
    if let (true, Some(p)) = (idle_step(view), pass) {
        v.prefer(p, n, Why::Idle);
    }
    if land_now {
        let name = |i: usize| land(&acts[i]).map(|o| o.name);
        // Other land drops, and other uses of a land in hand (cycling, channel),
        // stay open beside it.
        let other_use = |a: &Act| match a {
            Act::PlayLand(_) => true,
            a => a.subject().and_then(|(id, _)| view.obj(id)).is_some_and(|o| o.is_land() && o.zone == Zone::Hand),
        };
        let others: Vec<usize> = (0..n).filter(|i| !lands.contains(i) && other_use(&acts[*i])).collect();
        if others.is_empty() && lands.iter().all(|&i| name(i) == name(lands[0])) {
            v.prefer(lands[0], n, Why::Land);
        } else {
            for i in (0..n).filter(|i| !lands.contains(i) && !others.contains(i)) {
                v.lean(i, Why::LandFirst);
            }
            // A land that leaves fewer different spells castable this turn than
            // another would.
            let casts: Vec<Option<usize>> = lands.iter().map(|&i| ahead.castable_after(i)).collect();
            let most = casts.iter().flatten().copied().max().unwrap_or(0);
            for (&i, _) in lands.iter().zip(&casts).filter(|(_, c)| c.is_some_and(|c| c < most)) {
                v.lean(i, Why::LandColour);
            }
        }
    }
    for (i, o) in outs.iter().enumerate() {
        let Some(o) = o else { continue };
        if o.nothing && o.effect == Effect::None && !ahead.of_use(view, i) {
            v.strike(i, Why::Nothing);
        } else if o.nothing {
            v.lean(i, Why::Nothing);
        } else if base.is_some_and(|b| lookahead::harmful(o, view, b)) {
            v.lean(i, Why::Harmful);
        }
    }
    let Some(p) = pass else { return };
    if view.my_turn() && empty && !land_now && view.step == Step::PostCombatMain {
        // Only a permanent that adds to the board: a removal spell, a sweeper or a
        // borrowed creature may be worth keeping, and a second copy of a legend adds
        // nothing. An Aura has to add more than itself: make a creature bigger or
        // theirs smaller.
        let now = board(view);
        let adds = |i: usize| {
            let Act::Cast(id) = acts[i] else { return false };
            let Some(o) = view.obj(id) else { return false };
            !o.is(Types::SORCERY | Types::INSTANT) && outs[i].is_some_and(|x| x.board >= now + if o.aura { 2.5 } else { 0.5 })
        };
        let open: Vec<usize> = (0..n).filter(|&i| v.why(i).is_none()).collect();
        let hold = open.iter().any(|&i| instant_speed(view, &acts[i]));
        if !hold && open.iter().any(|&i| adds(i)) {
            v.lean(p, Why::Unused);
        }
    }
}

/// Option `i` wins: certain only if the opponent can't answer it and no hidden card and no
/// chance has a part in it.
fn wins(view: &View, i: usize, ahead: &mut dyn Ahead, v: &mut Verdict) {
    if can_answer(view, view.opp()) || !ahead.wins_surely(i) {
        v.prefer(i, view.options.len(), Why::Wins);
    } else {
        v.force(i, Why::Wins);
    }
}

fn targets(view: &View, ahead: &mut dyn Ahead, v: &mut Verdict) {
    let n = view.options.len();
    let now = board(view);
    // Taking a cast back doesn't exist here; it does in views made from phase, on which
    // these rules are compared with phase's.
    let outs: Vec<Option<Outcome>> = (0..n).map(|i| if view.options[i] == Act::Cancel { None } else { ahead.explore(i) }).collect();
    if let Some(i) = (0..n).find(|&i| outs[i].is_some_and(|o| o.wins) && ahead.wins_anyway(i)) {
        return wins(view, i, ahead, v);
    }
    small_targets(view, v);
    let ok = |o: &Option<Outcome>| o.is_some_and(|o| !lookahead::harmful(&o, view, now));
    if !outs.iter().any(ok) {
        return;
    }
    for (i, _) in outs.iter().enumerate().filter(|(_, o)| o.is_some() && !ok(o)) {
        v.lean(i, Why::Harmful);
    }
    // A choice that makes the spell do nothing (X = 0, a target it can't affect) is
    // struck while one that does something, and costs neither board nor life, is
    // left. With the spell already on the stack there is no "before" to compare with,
    // so a target or X that leaves the board's value where it is counts as nothing when
    // another one raises it. An offer that costs mana, cards or counters is the seat's
    // to refuse. (No card is spent here that isn't with the other options, too: while a
    // spell is cast nothing is ever called nothing, and a card that goes otherwise shows.)
    let w = view.ask.waiting;
    let offer = matches!(w, Waiting::OptionalEffectChoice | Waiting::OptionalCostChoice);
    let free = |o: &Outcome| o.board >= now - 0.01 && !(offer && o.paid);
    let does = outs.iter().any(|o| ok(o) && o.is_some_and(|o| o.effect == Effect::Seen && free(&o)));
    let plain = matches!(w, Waiting::TargetSelection | Waiting::TriggerTargetSelection | Waiting::ChooseXValue);
    let raises = plain && outs.iter().flatten().any(|o| o.best >= now + 0.5 && free(o));
    if !does && !raises {
        return;
    }
    for (i, o) in outs.iter().enumerate() {
        let Some(o) = o else { continue };
        if o.nothing && o.effect == Effect::None {
            v.strike(i, Why::Nothing);
        } else if o.nothing || raises && (o.best - now).abs() < 0.01 {
            v.lean(i, Why::Nothing);
        }
    }
}

/// When every target on offer is a creature of the opponent's: advice against all but
/// the biggest (power plus toughness, damage not counted). `mtg_ai::floor::small_targets`.
fn small_targets(view: &View, v: &mut Verdict) {
    let size = |act: &Act| {
        let target = match act {
            Act::Target(Some(t)) => t,
            Act::Targets(t) if t.len() == 1 => &t[0],
            _ => return None,
        };
        let Tgt::Card(id) = target else { return None };
        let o = view.obj(*id)?;
        (o.zone == Zone::Battlefield && o.controller != view.me && o.is_creature()).then_some(o.power as i32 + o.toughness as i32)
    };
    // Taking the cast back is in views made from phase only.
    let mut sizes = Vec::with_capacity(view.options.len());
    for (i, act) in view.options.iter().enumerate().filter(|(_, a)| **a != Act::Cancel) {
        let Some(s) = size(act) else { return };
        sizes.push((i, s));
    }
    let Some(top) = sizes.iter().map(|x| x.1).max() else { return };
    for (i, _) in sizes.iter().filter(|x| x.1 < top) {
        v.lean(*i, Why::SmallTarget);
    }
}

/// `lookahead::value` of the view itself (the game isn't over at a question).
pub fn board(view: &View) -> f32 {
    let worth = |o: &Obj| {
        if o.is_creature() {
            (o.power.max(0) + (o.toughness - o.damage as i32).max(0)) as f32
        } else if o.is_land() {
            1.0
        } else {
            2.0
        }
    };
    let side = |seat: u8| view.permanents(seat).map(worth).sum::<f32>() + 0.5 * view.players[seat as usize].life as f32;
    side(view.me) - side(view.opp())
}

/// A step in which the floor passes unless it could win: upkeep and draw step,
/// and my own end step and cleanup, with an empty stack.
pub fn idle_step(view: &View) -> bool {
    view.stack.is_empty() && (matches!(view.step, Step::Upkeep | Step::Draw) || view.my_turn() && matches!(view.step, Step::End | Step::Cleanup))
}

/// Instants, flash and every ability (`mtg_ai::floor::instant_speed`).
pub fn instant_speed(view: &View, act: &Act) -> bool {
    match act {
        Act::Cast(id) => view.obj(*id).is_some_and(|o| o.is_quick()),
        Act::Activate { .. } => true,
        _ => false,
    }
}

/// Whether `seat` may still change what is about to happen, as `view.me` sees it
/// (floor.md 4.7): a card in the opponent's hand (`players[..].hand`), of my own
/// only quick ones; `Obj::activates`; in graveyard or exile what it owns that is
/// `usable_there`, and in exile also what is face down or `permitted`.
pub fn can_answer(view: &View, seat: u8) -> bool {
    if seat != view.me && view.players[seat as usize].hand > 0 {
        return true;
    }
    view.objs.iter().any(|o| match o.zone {
        Zone::Hand => seat == view.me && o.owner == seat && o.is_quick(),
        Zone::Battlefield => o.controller == seat && o.activates,
        Zone::Graveyard => o.owner == seat && o.usable_there,
        Zone::Exile => o.owner == seat && (o.face_down || o.usable_there || o.permitted),
        _ => false,
    })
}

/// Whether combat damage to `seat` goes by the numbers: it can't answer, there is
/// no emblem, and no permanent has a `rule`.
pub fn by_numbers(view: &View, seat: u8) -> bool {
    !can_answer(view, seat) && !view.objs.iter().any(|o| o.zone == Zone::Command || o.on_battlefield() && o.rule)
}

/// The look-aheads in worlds dealt from the game.
struct Worlds<'a> {
    scene: &'a Scene<'a>,
    /// The world of the decision, once a rule has asked for it; None inside: it
    /// couldn't be dealt, and every rule that needs it says nothing.
    world: Option<Option<Layer>>,
    trouble: Trouble,
}

impl Worlds<'_> {
    /// Runs `f` in the world of the decision.
    fn with<T>(&mut self, f: impl FnOnce(&Scene, &Layer, &mut Trouble) -> T) -> Option<T> {
        let (scene, trouble) = (self.scene, &mut self.trouble);
        let world = self.world.get_or_insert_with(|| deal(scene, scene.seed, trouble));
        world.as_ref().and_then(|w| caught(trouble, |t| f(scene, w, t)))
    }
}

/// None if `f` panics: what it would have found stays unknown, counted, and the rest of
/// the verdict stands (as in `mtg_ai::floor`'s `explore_caught`).
fn caught<T>(trouble: &mut Trouble, f: impl FnOnce(&mut Trouble) -> T) -> Option<T> {
    match catch_unwind(AssertUnwindSafe(|| f(trouble))) {
        Ok(x) => Some(x),
        Err(e) => {
            trouble.add(format!("panic: {}", super::panic_text(&*e)));
            None
        }
    }
}

/// A world that asks the same question with as many options. None is counted.
pub(super) fn deal(scene: &Scene, seed: u64, trouble: &mut Trouble) -> Option<Layer> {
    match scene.layer.deal(scene.view.me, seed) {
        Ok(w) if scene.step.is_none() && w.options().len() != scene.view.options.len() => {
            trouble.add(format!("deal: other options at {}", scene.view.ask.waiting.name()));
            None
        }
        Ok(w) => Some(w),
        Err(why) => {
            trouble.add(format!("deal: {why}"));
            None
        }
    }
}

impl Ahead for Worlds<'_> {
    fn explore(&mut self, i: usize) -> Option<Outcome> {
        self.with(|s, w, t| lookahead::explore(w, s.view.me, &w.options()[i].mv, s.view.options[i].subject(), t))?
    }

    fn passing(&mut self, _pass: usize) -> Option<f32> {
        self.with(|s, w, t| lookahead::passing(w, s.view.me, t))?
    }

    /// Asked only of an option that wins in the world of the decision.
    fn wins_anyway(&mut self, i: usize) -> bool {
        let scene = self.scene;
        caught(&mut self.trouble, |t| lookahead::wins_anyway(scene, i, t)).unwrap_or(false)
    }

    fn wins_surely(&mut self, i: usize) -> bool {
        self.with(|s, w, t| lookahead::wins_surely(w, s.view.me, &w.options()[i].mv, s.view.options[i].subject(), t)).unwrap_or(false)
    }

    fn of_use(&mut self, view: &View, i: usize) -> bool {
        // What can't be told counts as "may be".
        let leaves = |s: &Scene, w: &Layer, t: &mut Trouble| lookahead::leaves_a_card(w, s.view.me, &w.options()[i].mv, s.view.options[i].subject(), t);
        spent::of_use(view) && self.with(leaves).flatten().unwrap_or(true)
    }

    fn castable_after(&mut self, land: usize) -> Option<usize> {
        self.with(|s, w, t| lookahead::castable_after(w, s.view.me, &w.options()[land].mv, t))?
    }

    fn doomed(&mut self) -> Vec<bool> {
        let n = self.scene.step.map_or(self.scene.view.options.len(), |d| d.options().len());
        if !doom::threatened(self.scene.view) {
            return vec![false; n];
        }
        self.with(|s, w, t| {
            // Seeds apart from those of the look-ahead's own worlds.
            let mut more = |k: u64, t: &mut Trouble| deal(s, mix(s.seed ^ 0xD00D ^ k), t);
            doom::doomed(w, &mut more, s.view, s.step, t)
        })
        .unwrap_or_else(|| vec![false; n])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::tests::plain;
    use crate::view::tests::empty;
    use crate::view::{Attacker, Combat, Entry, Id, Player};

    /// Look-aheads told beforehand; `asked` counts the options looked at.
    #[derive(Default)]
    struct Told {
        outs: Vec<Option<Outcome>>,
        pass: Option<f32>,
        only_here: bool,
        by_luck: bool,
        of_use: bool,
        casts: Vec<Option<usize>>,
        dead: Vec<bool>,
        asked: usize,
    }

    impl Ahead for Told {
        fn explore(&mut self, i: usize) -> Option<Outcome> {
            self.asked += 1;
            self.outs[i]
        }
        fn passing(&mut self, _pass: usize) -> Option<f32> {
            self.pass
        }
        fn wins_anyway(&mut self, _i: usize) -> bool {
            !self.only_here
        }
        fn wins_surely(&mut self, _i: usize) -> bool {
            !self.by_luck
        }
        fn of_use(&mut self, _view: &View, _i: usize) -> bool {
            self.of_use
        }
        fn castable_after(&mut self, land: usize) -> Option<usize> {
            self.casts[land]
        }
        fn doomed(&mut self) -> Vec<bool> {
            self.dead.clone()
        }
    }

    const PLAIN: Outcome = Outcome { wins: false, nothing: false, effect: Effect::Seen, best: 0.0, board: 0.0, gains: false, paid: false, complete: true };
    const WINS: Outcome = Outcome { wins: true, best: 1e6, board: 1e6, ..PLAIN };
    const NOTHING: Outcome = Outcome { nothing: true, effect: Effect::None, ..PLAIN };

    fn card(id: u32, name: &'static str, types: u8, zone: Zone, seat: u8) -> Obj {
        Obj { types: Types(types), ..Obj::plain(Id(id), plain(name), zone, seat) }
    }

    /// My first main phase, both at 20 life, nobody with a hidden card.
    fn main_phase(objs: Vec<Obj>, options: Vec<Act>) -> View {
        View { players: [Player { life: 20, ..Player::default() }; 2], objs, options, ..empty() }
    }

    fn told(view: &View, mut a: Told) -> (Told, Verdict) {
        let n = view.options.len();
        a.outs.resize(n, None);
        a.casts.resize(n, None);
        a.dead.resize(n, false);
        let v = decide(view, None, &mut a);
        (a, v)
    }

    #[test]
    fn a_hand_is_kept_by_its_lands() {
        let hand = |lands: u32| (0..7).map(|k| card(k, "x", if k < lands { Types::LAND } else { Types::CREATURE }, Zone::Hand, 0)).collect::<Vec<_>>();
        let ask = |lands| {
            let mut v = main_phase(hand(lands), vec![Act::Mulligan { again: false }, Act::Mulligan { again: true }]);
            v.ask.waiting = Waiting::MulliganDecision;
            told(&v, Told::default()).1.leans
        };
        assert_eq!(ask(3), [(1, Why::Keep)]);
        assert_eq!(ask(0), [(0, Why::Mulligan)]);
        assert_eq!(ask(7), [(0, Why::Mulligan)]);
    }

    #[test]
    fn a_sure_win_is_played_and_one_that_can_be_answered_is_advised() {
        let mut v = main_phase(vec![card(1, "Shock", Types::INSTANT, Zone::Hand, 0)], vec![Act::Pass, Act::Cast(Id(1))]);
        let wins = || Told { outs: vec![None, Some(WINS)], ..Told::default() };
        assert_eq!(told(&v, wins()).1.forced, Some((1, Why::Wins)));
        // Only in this world: no win at all.
        let (_, o) = told(&v, Told { only_here: true, ..wins() });
        assert_eq!((o.forced, o.leans), (None, vec![]));
        // By a card of the library or by chance: advice.
        let (_, o) = told(&v, Told { by_luck: true, ..wins() });
        assert_eq!((o.forced, o.leans), (None, vec![(0, Why::Wins)]));
        v.players[1].hand = 1;
        let (_, o) = told(&v, wins());
        assert_eq!((o.forced, o.leans), (None, vec![(0, Why::Wins)]));
    }

    #[test]
    fn of_the_opponents_creatures_the_biggest_is_advised() {
        let size = |id, power, toughness, zone, seat| Obj { power, toughness, ..card(id, "x", Types::CREATURE, zone, seat) };
        let on = |id| Act::Target(Some(Tgt::Card(Id(id))));
        let ask = |last: Obj, options: Vec<Act>| {
            let mut v = main_phase(vec![size(1, 2, 2, Zone::Battlefield, 1), Obj { damage: 4, ..size(2, 1, 5, Zone::Battlefield, 1) }, last], options);
            v.ask.waiting = Waiting::TargetSelection;
            told(&v, Told::default()).1.leans
        };
        let third = || size(3, 3, 3, Zone::Battlefield, 1);
        // Damage doesn't count; the biggest share the honour.
        assert_eq!(ask(third(), vec![on(1), on(2), on(3)]), [(0, Why::SmallTarget)]);
        assert_eq!(ask(third(), vec![Act::Cancel, on(3), Act::Targets(vec![Tgt::Card(Id(1))])]), [(2, Why::SmallTarget)]);
        assert_eq!(ask(third(), vec![Act::Cancel, on(1)]), []);
        // Nothing is said if one target isn't a creature of theirs on the battlefield, or is no target.
        assert_eq!(ask(size(3, 3, 3, Zone::Battlefield, 0), vec![on(1), on(3)]), []);
        assert_eq!(ask(size(3, 3, 3, Zone::Graveyard, 1), vec![on(1), on(3)]), []);
        assert_eq!(ask(Obj { types: Types(Types::LAND), ..third() }, vec![on(1), on(3)]), []);
        assert_eq!(ask(third(), vec![on(1), on(3), Act::Target(Some(Tgt::Player(1)))]), []);
        assert_eq!(ask(third(), vec![on(1), on(3), Act::Target(None)]), []);
        assert_eq!(ask(third(), vec![on(1), Act::Targets(vec![Tgt::Card(Id(1)), Tgt::Card(Id(3))])]), []);
    }

    #[test]
    fn upkeep_is_passed_and_looked_at_only_near_a_win() {
        let mut v = main_phase(vec![card(1, "Shock", Types::INSTANT, Zone::Hand, 0)], vec![Act::Pass, Act::Cast(Id(1))]);
        v.step = Step::Upkeep;
        let (a, o) = told(&v, Told::default());
        assert_eq!((a.asked, o.leans), (0, vec![(1, Why::Idle)]));
        v.players[1].life = 10;
        assert_eq!(told(&v, Told::default()).0.asked, 1);
        // With something on the stack no step is idle.
        v.stack = vec![Entry { controller: 1, source: None, name: None }];
        assert!(!idle_step(&v));
    }

    #[test]
    fn a_land_comes_first() {
        let land = |id, name| card(id, name, Types::LAND, Zone::Hand, 0);
        let bear = card(3, "Bear", Types::CREATURE, Zone::Hand, 0);
        let options = vec![Act::Pass, Act::PlayLand(Id(1)), Act::PlayLand(Id(2)), Act::Cast(Id(3))];
        let same = main_phase(vec![land(1, "Forest"), land(2, "Forest"), bear.clone()], options.clone());
        assert_eq!(told(&same, Told::default()).1.leans, [(0, Why::Land), (2, Why::Land), (3, Why::Land)]);
        // Two different ones: which is the seat's to say, but one casts more.
        let other = main_phase(vec![land(1, "Forest"), land(2, "Island"), bear.clone()], options);
        let o = told(&other, Told { casts: vec![None, Some(2), Some(1), None], ..Told::default() }).1;
        assert_eq!(o.leans, [(0, Why::LandFirst), (3, Why::LandFirst), (2, Why::LandColour)]);
        // A land with cycling: the other use stays open.
        let cycle = main_phase(vec![land(1, "Forest"), bear], vec![Act::Pass, Act::PlayLand(Id(1)), Act::Activate { source: Id(1), index: 1 }]);
        assert_eq!(told(&cycle, Told::default()).1.leans, [(0, Why::LandFirst)]);
        // An ability of a land in play is no other use of the one in hand.
        let mut in_play = cycle.clone();
        in_play.objs.push(card(4, "Mutavault", Types::LAND, Zone::Battlefield, 0));
        in_play.options[2] = Act::Activate { source: Id(4), index: 1 };
        assert_eq!(told(&in_play, Told::default()).1.leans, [(0, Why::Land), (2, Why::Land)]);
        // Nor is the land on the back of a spell a land drop to be made first.
        let back = main_phase(vec![card(1, "Boggart Trawler", Types::CREATURE, Zone::Hand, 0)], vec![Act::Pass, Act::PlayLand(Id(1)), Act::Cast(Id(1))]);
        assert_eq!(told(&back, Told::default()).1.leans, []);
    }

    #[test]
    fn what_does_nothing_is_struck_and_what_harms_advised_against() {
        let v = main_phase(vec![card(1, "a", Types::SORCERY, Zone::Hand, 0), card(2, "b", Types::SORCERY, Zone::Hand, 0), card(3, "c", Types::SORCERY, Zone::Hand, 0)], vec![Act::Pass, Act::Cast(Id(1)), Act::Cast(Id(2)), Act::Cast(Id(3))]);
        let bad = Outcome { best: -2.0, ..PLAIN };
        let maybe = Outcome { nothing: true, ..PLAIN };
        let o = told(&v, Told { outs: vec![None, Some(NOTHING), Some(bad), Some(maybe)], ..Told::default() }).1;
        assert_eq!((o.struck, o.leans), (vec![(1, Why::Nothing)], vec![(2, Why::Harmful), (3, Why::Nothing)]));
        // The card spent may still be good for something: advice, no ban.
        let o = told(&v, Told { outs: vec![None, Some(NOTHING), Some(bad), Some(maybe)], of_use: true, ..Told::default() }).1;
        assert_eq!((o.struck, o.leans), (vec![], vec![(1, Why::Nothing), (2, Why::Harmful), (3, Why::Nothing)]));
        // Something gained: up to 3 points are the seat's to pay.
        let trade = Outcome { gains: true, ..bad };
        assert_eq!(told(&v, Told { outs: vec![None, Some(trade), None, None], ..Told::default() }).1.leans, []);
    }

    #[test]
    fn mana_left_in_the_second_main_phase_goes_to_a_permanent() {
        let ask = |types: u8, aura: bool, board: f32| {
            let mut v = main_phase(vec![Obj { aura, ..card(1, "x", types, Zone::Hand, 0) }], vec![Act::Pass, Act::Cast(Id(1))]);
            v.step = Step::PostCombatMain;
            told(&v, Told { outs: vec![None, Some(Outcome { board, best: board, ..PLAIN })], ..Told::default() }).1.leans
        };
        assert_eq!(ask(Types::CREATURE, false, 4.0), [(0, Why::Unused)]);
        assert_eq!(ask(Types::CREATURE, false, 0.4), []);
        assert_eq!(ask(Types::SORCERY, false, 4.0), []);
        assert_eq!(ask(Types::ENCHANTMENT, true, 2.0), []);
        assert_eq!(ask(Types::ENCHANTMENT, true, 2.5), [(0, Why::Unused)]);
    }

    #[test]
    fn a_target_that_changes_nothing_is_struck_beside_one_that_does() {
        let bear = |id, seat| Obj { power: 2, toughness: 2, ..card(id, "Bear", Types::CREATURE, Zone::Battlefield, seat) };
        let mut v = main_phase(vec![bear(1, 0), bear(2, 1), bear(3, 1)], vec![1, 2, 3].into_iter().map(|k| Act::Target(Some(crate::act::Tgt::Card(Id(k))))).chain([Act::Cancel]).collect());
        v.ask.waiting = Waiting::TargetSelection;
        // Mine against two of theirs: -4 now.
        assert_eq!(board(&v), -4.0);
        let at = |x| Outcome { best: x, board: x, ..PLAIN };
        let (own, kills, nothing) = (at(-8.0), Outcome { gains: true, ..at(0.0) }, Outcome { best: -4.0, board: -4.0, ..NOTHING });
        let (a, o) = told(&v, Told { outs: vec![Some(own), Some(kills), Some(nothing), None], ..Told::default() });
        assert_eq!((a.asked, o.struck, o.leans), (3, vec![(2, Why::Nothing)], vec![(0, Why::Harmful)]));
        // All of them bad: nothing to say.
        let o = told(&v, Told { outs: vec![Some(own), Some(own), Some(own), None], ..Told::default() }).1;
        assert_eq!((o.struck.len(), o.leans.len()), (0, 0));
    }

    /// "You may pay": what it does for mana or a card isn't free, so to refuse isn't to do
    /// nothing. The same with a target is.
    #[test]
    fn an_offer_that_costs_something_may_be_refused() {
        let mut v = main_phase(vec![], vec![Act::Optional(true), Act::Optional(false)]);
        let ask = |v: &View, paid| told(v, Told { outs: vec![Some(Outcome { paid, ..PLAIN }), Some(NOTHING)], ..Told::default() }).1.struck;
        for w in [Waiting::OptionalEffectChoice, Waiting::OptionalCostChoice] {
            v.ask.waiting = w;
            assert_eq!((ask(&v, true), ask(&v, false)), (vec![], vec![(1, Why::Nothing)]), "{w:?}");
        }
        v.ask.waiting = Waiting::ModeChoice;
        assert_eq!(ask(&v, true), [(1, Why::Nothing)]);
    }

    /// Up to twelve modes, values of X or offers are looked at; targets always.
    #[test]
    fn many_values_of_x_are_not_looked_at() {
        let asked = |n: u32, w| {
            let mut v = main_phase(vec![], (0..n).map(Act::X).collect());
            v.ask.waiting = w;
            told(&v, Told::default()).0.asked
        };
        assert_eq!([12, 13].map(|n| asked(n, Waiting::ChooseXValue)), [12, 0]);
        assert_eq!([12, 13].map(|n| asked(n, Waiting::TargetSelection)), [12, 13]);
        assert_eq!(asked(2, Waiting::SearchChoice), 0);
    }

    #[test]
    fn a_sure_loss_is_struck_but_never_everything() {
        let v = main_phase(vec![], vec![Act::Optional(true), Act::Optional(false), Act::Branch(0)]);
        let v = View { ask: crate::view::Ask { waiting: Waiting::ReplacementChoice, ..v.ask.clone() }, ..v };
        assert_eq!(told(&v, Told { dead: vec![true, false, true], ..Told::default() }).1.struck, [(0, Why::Loses), (2, Why::Loses)]);
        assert_eq!(told(&v, Told { dead: vec![true; 3], ..Told::default() }).1.struck, []);
        // One option: nothing to judge.
        let one = View { options: vec![Act::Pass], ..v };
        assert_eq!(told(&one, Told { dead: vec![true], ..Told::default() }).1.struck, []);
    }

    #[test]
    fn who_can_answer_and_when_numbers_are_enough() {
        let base = main_phase(vec![card(1, "Forest", Types::LAND, Zone::Battlefield, 1)], vec![]);
        let with = |o: Obj| View { objs: vec![base.objs[0].clone(), o], ..base.clone() };
        assert!(!can_answer(&base, 1) && by_numbers(&base, 1));
        assert!(can_answer(&with(Obj { activates: true, ..card(2, "x", Types::CREATURE, Zone::Battlefield, 1) }), 1));
        assert!(!can_answer(&with(Obj { activates: true, ..card(2, "x", Types::CREATURE, Zone::Battlefield, 0) }), 1));
        assert!(can_answer(&with(Obj { usable_there: true, ..card(2, "x", Types::SORCERY, Zone::Graveyard, 1) }), 1));
        assert!(can_answer(&with(Obj { face_down: true, ..card(2, "x", Types::CREATURE, Zone::Exile, 1) }), 1));
        assert!(can_answer(&with(Obj { permitted: true, ..card(2, "x", Types::CREATURE, Zone::Exile, 1) }), 1));
        assert!(!can_answer(&with(card(2, "x", Types::CREATURE, Zone::Exile, 1)), 1) && !can_answer(&with(card(2, "x", Types::SORCERY, Zone::Graveyard, 1)), 1));
        // My own hand: only what is quick. The opponent's: any card.
        assert!(!can_answer(&with(card(2, "x", Types::SORCERY, Zone::Hand, 0)), 0));
        assert!(can_answer(&with(card(2, "x", Types::INSTANT, Zone::Hand, 0)), 0));
        let mut held = base.clone();
        held.players[1].hand = 1;
        assert!(can_answer(&held, 1) && !can_answer(&held, 0));
        // A rule of its own on either side, or an emblem.
        assert!(!by_numbers(&with(Obj { rule: true, ..card(2, "x", Types::CREATURE, Zone::Battlefield, 0) }), 1));
        assert!(!by_numbers(&with(card(2, "x", 0, Zone::Command, 0)), 1));
    }

    #[test]
    fn a_board_in_points() {
        let creature = |id, seat, power, toughness, damage| Obj { power, toughness, damage, ..card(id, "x", Types::CREATURE, Zone::Battlefield, seat) };
        let mut v = main_phase(vec![creature(1, 0, 3, 3, 1), creature(2, 0, -2, 1, 5), card(3, "Forest", Types::LAND, Zone::Battlefield, 0), card(4, "Ring", Types::ARTIFACT, Zone::Battlefield, 1)], vec![]);
        v.players[1].life = 10;
        assert_eq!(board(&v), 5.0 + 1.0 + 10.0 - 2.0 - 5.0);
    }

    /// One look-ahead that panics costs its own answer, not the verdict.
    #[test]
    fn a_panic_costs_one_answer() {
        let layer = Layer::new(crate::eng::tests::bare());
        let view = main_phase(vec![], vec![Act::Pass, Act::Pass]);
        let scene = Scene { view: &view, step: None, layer: &layer, seed: 1 };
        let mut w = Worlds { scene: &scene, world: Some(Some(layer.clone())), trouble: Trouble::default() };
        assert_eq!(w.with(|_, _, _| -> u8 { panic!("in one option") }), None);
        assert_eq!(w.with(|_, _, t| { t.add("x"); 7 }), Some(7));
        assert_eq!(w.trouble.seen.into_iter().collect::<Vec<_>>(), [("panic: in one option".to_string(), 1), ("x".to_string(), 1)]);
    }

    #[test]
    fn danger_is_an_attack_on_me_or_their_spell() {
        let mut v = main_phase(vec![], vec![]);
        assert!(!doom::threatened(&v));
        v.stack = vec![Entry { controller: 0, source: None, name: None }];
        assert!(!doom::threatened(&v));
        v.stack[0].controller = 1;
        assert!(doom::threatened(&v));
        v.stack.clear();
        v.combat = Some(Combat { attackers: vec![Attacker { id: Id(1), at: None, blocked: false, blockers: vec![] }], ..Combat::default() });
        v.step = Step::DeclareBlockers;
        assert!(!doom::threatened(&v), "my own attack");
        v.active = 1;
        assert!(doom::threatened(&v));
        v.combat = Some(Combat { attackers: vec![Attacker { id: Id(1), at: Some(Id(2)), blocked: false, blockers: vec![] }], ..Combat::default() });
        assert!(!doom::threatened(&v), "at a planeswalker");
        v.combat = Some(Combat { attackers: vec![Attacker { id: Id(1), at: None, blocked: false, blockers: vec![] }], ..Combat::default() });
        v.step = Step::EndCombat;
        assert!(!doom::threatened(&v), "the damage has been dealt");
    }
}
