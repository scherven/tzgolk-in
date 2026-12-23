//! One decision as the net sees it: the bytes, ids and rows of
//! `mtg_ai::play::PlayDecision` from a [`View`]. inputs.md is the byte by byte
//! recipe; `tests/encoder.rs` compares every byte with phase's on real games.
//!
//! What to reuse from `mtg_ai`: all sizes and places (`play::*`), `Encoder`,
//! `Spec` and entity table (`PlayDecision::spec`, `entities`), `combat::encode_fights`,
//! `Declaration::facts`, `split_facts`, `target_facts`, `ctx().vocab`. Names
//! carry their vocabulary id and features (`names.rs`). No hash maps, no
//! `format!`, one pass over `view.objs` per call.

use std::sync::Arc;

use engine::types::identifiers::ObjectId;
use mtg_ai::combat::{self, signed, Declaration, Fight, Fighter, To};
use mtg_ai::encoder::{bytes, Encoder};
use mtg_ai::floor::{Verdict, Why};
use mtg_ai::play::{combat_obs, PlayDecision, ADVICE_AT, ANSWER_AT, CRE, CRE_SLOTS, D_ACT, HIDDEN_SLOT, LISTED_ACT, LISTED_OBS, N_POS, N_SEM, SIDE, SLOTS};
use mtg_room::vocab::CARD_F;
use selfplay::game::{Entities, Spec};
use smallvec::SmallVec;

use crate::act::{group, kind, Act, Tgt};
use crate::answers::answer;
use crate::names::Name;
use crate::steps;
use crate::view::{Id, Obj, Types, View, Zone};

/// `Spec::rules_version` of this engine (phase's is 1): a run can't be resumed
/// on the other engine, but nets load in both.
pub const RULES_VERSION: u32 = 1001;

/// One decision of one seat: a question, or one creature of an attack or block.
#[derive(Clone)]
pub struct Decision {
    pub view: Arc<View>,
    /// The declaration this is a step of; then its options are the options, and
    /// `view.options` is empty.
    pub step: Option<Declaration>,
    /// Action id per option; `u16::MAX`: not offered (struck by the floor, or
    /// more options than places: counted in `unnamed`).
    pub ids: Vec<u16>,
    /// Options that got no place among the ids. The game counts them in its notes.
    pub unnamed: usize,
    pub heuristic: Vec<f32>,
    /// `combat::STEPS` or `combat::FLOOR`.
    pub mode: u8,
    /// Per option the floor's reason against it (mode FLOOR; else empty).
    pub advice: Vec<Option<Why>>,
    /// Tests against phase only: rows leave out a number that happens to equal the
    /// id of a card the option names (`answers::answer`). Always false in a game.
    pub like_phase: bool,
}

/// What the floor did to a decision, for the game's counts (`FloorCount`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    /// It plays the one option left, for this reason.
    pub forced: Option<&'static str>,
    /// Reasons of the options it took off.
    pub struck: Vec<&'static str>,
    /// Two or more are left.
    pub open: bool,
}

impl Decision {
    /// The decision at a question. At an attack or block `step` is
    /// `steps::start(view)`; where that is None (no creature has two options, though
    /// the layer asks) there is no decision: the caller calls
    /// `Layer::declare_nothing` instead.
    pub fn new(view: Arc<View>, mode: u8, step: Option<Declaration>) -> Decision {
        let mut d = Decision { view, step, ids: Vec::new(), unnamed: 0, heuristic: Vec::new(), mode, advice: Vec::new(), like_phase: false };
        d.refresh();
        d
    }

    /// Ask about the next creature of the same declaration.
    pub fn step_to(&mut self, d: Declaration) {
        self.step = Some(d);
        self.advice.clear();
        self.refresh();
    }

    fn refresh(&mut self) {
        self.heuristic = match &self.step {
            None => crate::heuristic::score(&self.view),
            Some(d) => crate::heuristic::score_step(&self.view, d),
        };
        self.ids = self.assign_ids();
        self.unnamed = self.len() - self.live();
    }

    /// Puts the floor's verdict on the decision, as `PlayGame::floor_check` does: the
    /// advice is written down, then every option but the forced one is taken off,
    /// or the struck ones unless none would be left.
    pub fn judged(&mut self, v: &Verdict) -> Judged {
        self.advice = v.advice(self.len());
        if let Some((i, why)) = v.forced.filter(|f| self.ids[f.0] != u16::MAX) {
            self.ids.iter_mut().enumerate().filter(|(k, _)| *k != i).for_each(|(_, id)| *id = u16::MAX);
            return Judged { forced: Some(why.name()), ..Judged::default() };
        }
        let (before, mut out) = (self.ids.clone(), Judged::default());
        for &(i, why) in &v.struck {
            if std::mem::replace(&mut self.ids[i], u16::MAX) != u16::MAX {
                out.struck.push(why.name());
            }
        }
        if self.live() == 0 {
            self.ids = before;
        }
        out.open = self.live() >= 2;
        out
    }

    /// How many options there are.
    pub fn len(&self) -> usize {
        self.step.as_ref().map_or(self.view.options.len(), |d| d.options().len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Ids in the order of the options (inputs.md 6.1): 0 for the first pass; a
    /// semantic id `N_POS + vocab*N_SEM + kind` the first time a (card, kind)
    /// comes up, if the card is in the vocabulary; else the lowest free place
    /// from 1; `u16::MAX` when the 63 places are used up.
    fn assign_ids(&self) -> Vec<u16> {
        let n = self.len();
        let mut ids: Vec<u16> = Vec::with_capacity(n);
        let (mut passed, mut free) = (false, 1..N_POS as u16);
        let mut next = |act: Option<&Act>, about: Option<(Id, usize)>| {
            let id = if act == Some(&Act::Pass) && !passed {
                passed = true;
                Some(0)
            } else {
                let place = |(card, kind): (Id, usize)| {
                    let v = self.view.obj(card)?.name.vocab as usize;
                    (v != 0).then_some((N_POS + v * N_SEM + kind) as u16)
                };
                about.and_then(place).filter(|id| !ids.contains(id)).or_else(|| free.next())
            };
            ids.push(id.unwrap_or(u16::MAX));
        };
        match &self.step {
            None => self.view.options.iter().for_each(|a| next(Some(a), a.semantic(&self.view))),
            // An attack names the creature asked about, a block the attacker.
            Some(d) => d.options().iter().for_each(|to| {
                let about = match to {
                    To::Stay | To::Steps | To::Set(_) => None,
                    To::Attack(_) => d.asked().map(|x| (steps::id(x), kind::ATTACK)),
                    To::Block(a) => Some((steps::id(*a), kind::BLOCK)),
                };
                next(None, about)
            }),
        }
        ids
    }

    pub fn index_of(&self, id: u16) -> Option<usize> {
        self.ids.iter().position(|&x| x == id)
    }

    /// Options still offered.
    pub fn live(&self) -> usize {
        self.ids.iter().filter(|&&x| x != u16::MAX).count()
    }

    /// `PlayDecision::kind`: 1 attack, 2 block, 3 mulligan, 4 target, else 0.
    pub fn kind(&self) -> u8 {
        if let Some(d) = &self.step {
            return if d.is_block() { 2 } else { 1 };
        }
        let of = |a: &Act| match a {
            Act::Mulligan { .. } => Some(3),
            Act::Target(_) | Act::Targets(_) => Some(4),
            _ => None,
        };
        self.view.options.iter().find_map(of).unwrap_or(0)
    }

    /// The bytes at 72 of a row that isn't a step's: `combat::other_facts`.
    fn facts(&self, act: &Act) -> [u8; combat::FACTS] {
        let v = &*self.view;
        let creature = |id: Id| v.obj(id).filter(|o| o.is_creature()).map(steps::fighter);
        match act {
            Act::Damage { to, trample, .. } => {
                let Some(split) = &v.ask.split else { return [0; combat::FACTS] };
                let dies = |x: &(Id, u32)| split.slots.iter().any(|s| s.0 == x.0 && x.1 >= s.1);
                let dead: Vec<Fighter> = to.iter().filter(|x| dies(x)).filter_map(|x| creature(x.0)).collect();
                combat::split_facts(creature(split.source).as_ref(), &dead, *trample)
            }
            Act::Activate { index, .. } => {
                let mut f = [0; combat::FACTS];
                f[31] = bytes(*index as usize + 1);
                f
            }
            _ => match act.target() {
                Some(Tgt::Card(id)) => combat::target_facts(creature(id).as_ref(), v.ask.before.and_then(creature).as_ref()),
                _ => [0; combat::FACTS],
            },
        }
    }

    /// The row of option `i`, but for the bytes that are the same for all.
    fn row(&self, i: usize, options: &Options, row: &mut [u8]) {
        let v = &*self.view;
        let primary = match options {
            Options::Acts(acts) => {
                let act = &acts[i];
                row[act.group()] = 1;
                row[LISTED_ACT..ADVICE_AT].copy_from_slice(&self.facts(act));
                act.primary()
            }
            Options::Steps(d, to) => {
                row[if d.is_block() { group::BLOCK } else { group::ATTACK }] = 1;
                row[LISTED_ACT..ADVICE_AT].copy_from_slice(&d.facts(to[i]));
                d.asked().filter(|_| matches!(to[i], To::Attack(_) | To::Block(_))).map(steps::id)
            }
        };
        let card = primary.and_then(|id| v.obj(id));
        if let Some(o) = card {
            row[16..16 + CARD_F].copy_from_slice(o.name.feat);
            row[68] = u8::from(o.on_battlefield());
            row[69] = u8::from(o.controller == v.me);
        }
        match options {
            // The whole declaration so far, with this option.
            Options::Steps(d, to) => {
                let more = usize::from(to[i] != To::Stay);
                if d.is_block() {
                    let n = bytes(d.blocks().len() + more);
                    (row[56], row[59]) = (n, n);
                } else {
                    let power = |o: &Obj| o.power.max(0) as usize;
                    let n = bytes(d.attacks().len() + more);
                    (row[56], row[57]) = (n, n);
                    row[58] = bytes(d.attacks().iter().filter_map(|a| v.obj(steps::id(a.0))).chain(card).map(power).sum());
                }
            }
            Options::Acts(acts) => {
                if let Act::Select(cards) = &acts[i] {
                    row[56] = bytes(cards.len());
                    if cards.len() > 1 {
                        // The whole set, not its first card.
                        let known: SmallVec<[&Obj; 8]> = cards.iter().filter_map(|c| v.obj(*c)).collect();
                        for (k, r) in row[16..16 + CARD_F].iter_mut().enumerate() {
                            let sum: usize = known.iter().map(|o| usize::from(o.name.feat[k])).sum();
                            *r = bytes((sum + known.len() / 2) / known.len().max(1));
                        }
                    }
                }
                match acts[i].target() {
                    Some(Tgt::Player(p)) => row[if p == v.me { 61 } else { 60 }] = 1,
                    Some(Tgt::Card(id)) => {
                        if let Some(o) = v.obj(id) {
                            row[if o.controller == v.me { 63 } else { 62 }] = 1;
                            (row[64], row[65]) = (signed(o.power, 1), signed(o.toughness, 1));
                        }
                    }
                    None => {}
                }
            }
        }
        if self.mode == combat::FLOOR {
            let said = match options {
                Options::Acts(acts) => answer(v, Some(&acts[i]), &acts[i].named(), self.like_phase),
                Options::Steps(d, to) => {
                    let named: SmallVec<[Id; 2]> = d.asked().map(steps::id).into_iter().chain(steps::target(to[i])).collect();
                    answer(v, None, &named, self.like_phase)
                }
            };
            row[ANSWER_AT..].copy_from_slice(&said);
            if let Some(why) = self.advice.get(i).copied().flatten() {
                row[ADVICE_AT + why as usize] = 1;
            }
        }
        row[66] = ((self.heuristic[i] + 8.0) * 4.0).clamp(0.0, 255.0) as u8;
        row[70] = bytes(i);
    }
}

/// The options of a decision as `row` reads them.
enum Options<'a> {
    Acts(&'a [Act]),
    Steps(&'a Declaration, Vec<To>),
}

/// The 24 bytes of each side, mine first (inputs.md 4.1), in one pass.
fn sides(v: &View, out: &mut [u8]) {
    let (mine, theirs) = out.split_at_mut(SIDE);
    let mut sides = if v.me == 0 { [mine, theirs] } else { [theirs, mine] };
    let add = |b: &mut u8, n: usize| *b = b.saturating_add(bytes(n));
    for (p, s) in v.players.iter().zip(&mut sides) {
        s[0] = signed(p.life, 20);
        (s[1], s[2], s[3]) = (bytes(p.library as usize), bytes(p.hand as usize), bytes(p.graveyard as usize));
    }
    for o in &v.objs {
        if o.zone == Zone::Exile {
            add(&mut sides[usize::from(o.owner)][4], 1);
        }
        if !o.on_battlefield() {
            continue;
        }
        let s = &mut *sides[usize::from(o.controller)];
        if o.is_land() {
            add(&mut s[5], 1);
            if !o.tapped {
                add(&mut s[6], 1);
                (0..5).for_each(|k| add(&mut s[12 + k], usize::from(o.basics >> k & 1)));
            }
        }
        if o.is_creature() {
            let power = o.power.max(0) as usize;
            add(&mut s[7], 1);
            add(&mut s[9], power);
            add(&mut s[10], o.toughness.max(0) as usize);
            if !o.tapped {
                add(&mut s[8], 1);
                add(&mut s[11], power);
            }
            add(&mut s[23], usize::from(o.sick));
        }
        add(&mut s[17], usize::from(o.is(Types::ARTIFACT)));
        add(&mut s[18], usize::from(o.is(Types::ENCHANTMENT)));
        if o.is(Types::PLANESWALKER) {
            add(&mut s[19], 1);
            add(&mut s[20], o.loyalty as usize);
        }
    }
    for e in &v.stack {
        add(&mut sides[usize::from(e.controller)][21], 1);
    }
}

/// A side's first 12 creatures, 14 bytes each (inputs.md 4.2).
fn creatures<'a>(list: impl Iterator<Item = &'a Obj>, out: &mut [u8]) {
    for (o, r) in list.zip(out.chunks_exact_mut(CRE)) {
        (r[0], r[1]) = (signed(o.power, 1), signed(o.toughness, 1));
        r[2] = u8::from(o.tapped);
        r[3] = bytes(o.damage as usize);
        r[4] = u8::from(o.sick);
        // The first eight keyword bits stand in the order of the bytes.
        (0..8).for_each(|k| r[5 + k] = (o.keys.0 >> k & 1) as u8);
        r[13] = bytes(o.mana_value as usize);
    }
}

impl Encoder for Decision {
    fn entities() -> Option<Arc<Entities>> {
        PlayDecision::entities()
    }

    fn spec() -> Spec {
        Spec { rules_version: RULES_VERSION, ..PlayDecision::spec() }
    }

    fn legal(&self, out: &mut Vec<u16>) {
        out.extend(self.ids.iter().copied().filter(|&id| id != u16::MAX));
    }

    /// inputs.md 4. `obs[2]` is always 1; `obs[436..442]` only with
    /// MTG_COMBAT_OBS=1 (`mtg_ai::play::combat_obs`); the last 128 bytes from
    /// `combat::encode_fights` (both our modes are in steps).
    fn encode(&self, obs: &mut [u8]) {
        debug_assert!(combat::in_steps(self.mode));
        let v = &*self.view;
        let sides_of = [v.me, v.opp()];
        obs.fill(0);
        obs[0] = bytes(v.turn as usize);
        obs[1] = u8::from(v.my_turn());
        obs[2] = 1;
        obs[3 + v.step as usize] = 1;
        obs[16 + v.ask.waiting.byte()] = 1;
        sides(v, &mut obs[48..48 + 2 * SIDE]);
        for (s, p) in sides_of.into_iter().enumerate() {
            creatures(v.creatures(p), &mut obs[96 + s * CRE * CRE_SLOTS..][..CRE * CRE_SLOTS]);
        }
        obs[432] = bytes(v.stack.len());
        obs[433] = u8::from(v.stack.last().is_some_and(|e| e.controller == v.me));
        obs[434] = bytes(self.len());
        obs[435] = bytes(v.players[v.me as usize].library as usize);
        if let Some(c) = v.combat.as_ref().filter(|_| combat_obs()) {
            let side = |o: &Obj| usize::from(o.controller != v.me);
            let (mut attackers, mut blockers) = ([(0, 0); 2], [0; 2]);
            for o in c.attackers.iter().filter_map(|a| v.obj(a.id)) {
                attackers[side(o)].0 += 1;
                attackers[side(o)].1 += o.power.max(0) as usize;
            }
            c.blockers.iter().filter_map(|b| v.obj(*b)).for_each(|o| blockers[side(o)] += 1);
            let [mine, theirs] = attackers;
            for (k, n) in [mine.0, mine.1, theirs.0, theirs.1, blockers[0], blockers[1]].into_iter().enumerate() {
                obs[436 + k] = bytes(n);
            }
        }
        if self.step.is_none() && v.attackers().is_empty() {
            return;
        }
        let declared = v.attackers().iter().map(|a| Fight {
            attacker: steps::oid(a.id),
            at_player: a.at.is_none(),
            blocked: a.blocked,
            by: a.blockers.iter().map(|b| steps::oid(*b)).collect(),
        });
        let sides = sides_of.map(|p| v.creatures(p).map(|o| steps::oid(o.id)).collect());
        let fighter = |id: &ObjectId| v.obj(steps::id(*id)).map(steps::fighter);
        let defender = v.players[usize::from(1 - v.active)].life;
        let blocks_declared = v.combat.as_ref().is_some_and(|c| c.blocks_declared);
        combat::encode_fights(declared.collect(), self.step.as_ref(), &sides, &fighter, defender, blocks_declared, &mut obs[LISTED_OBS..]);
    }

    /// inputs.md 5. The ids are summed, so their order means nothing, but it
    /// must be the same every time (rounding, and equal record files): in the order of
    /// `view.objs`, then the stack, then the deck. phase's own order is a hash
    /// map's, different in every run: compare with it sorted, never raw.
    fn encode_sparse(&self, out: &mut Vec<u32>) {
        let v = &*self.view;
        let id = |name: &Name, slot: u32| name.vocab * SLOTS + slot;
        // My cards that aren't in my library, for the deduction below.
        let mut elsewhere: SmallVec<[Name; 64]> = SmallVec::new();
        for o in &v.objs {
            let (mine, own) = (o.controller == v.me, o.owner == v.me);
            if own && o.zone != Zone::Library && !o.token {
                elsewhere.push(o.name);
            }
            let slot = match o.zone {
                Zone::Hand if own => 0,
                Zone::Battlefield => (if mine { 1 } else { 5 }) + u32::from(o.tapped),
                Zone::Graveyard => if own { 3 } else { 7 },
                Zone::Exile => if own { 4 } else { 8 },
                _ => continue,
            };
            out.push(id(&o.name, slot));
        }
        for e in &v.stack {
            out.extend(e.name.map(|n| id(&n, if e.controller == v.me { 9 } else { 10 })));
        }
        // My library by deduction: my deck less my cards seen elsewhere.
        for (name, n) in v.deck.iter() {
            let gone = elsewhere.iter().filter(|x| *x == name).count();
            out.extend(std::iter::repeat_n(id(name, 11), (*n as usize).saturating_sub(gone)));
        }
    }

    fn encode_hidden(&self, out: &mut [u8]) {
        let hand = &self.view.opp_hand;
        out.fill(0);
        out[0] = bytes(hand.len());
        for c in hand {
            // Of the card's features: 13 a land, 0 the mana value, 10 a creature.
            let f = c.feat;
            if f[13] > 0 {
                out[1] = out[1].saturating_add(1);
            } else {
                out[2] = out[2].saturating_add(f[0]);
                out[3] = out[3].saturating_add(u8::from(f[10] > 0));
            }
        }
    }

    /// In the order of `view.opp_hand`.
    fn encode_hidden_sparse(&self, out: &mut Vec<u32>) {
        out.extend(self.view.opp_hand.iter().map(|c| c.vocab * SLOTS + HIDDEN_SLOT));
    }

    /// inputs.md 6.3; advice and answer bytes only in mode FLOOR.
    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        let (n, lands) = (bytes(self.len()), bytes(self.view.lands_in_hand()));
        let options = match &self.step {
            None => Options::Acts(&self.view.options),
            Some(d) => Options::Steps(d, d.options()),
        };
        // `legal` lists the ids in the order of the options: look on from the last one.
        let mut at = 0;
        for (id, row) in legal.iter().zip(out.chunks_exact_mut(D_ACT)) {
            row.fill(0);
            let Some(i) = (at..self.ids.len()).chain(0..at).find(|&i| self.ids[i] == *id) else { continue };
            at = i + 1;
            self.row(i, &options, row);
            (row[67], row[71]) = (lands, n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A question with `n` options, each with a place. Built by hand: the bodies
    /// above aren't needed for what the floor does to it.
    fn decision(n: usize) -> Decision {
        let view = View { options: vec![crate::act::Act::Pass; n], ..crate::view::tests::empty() };
        let ids = (0..n as u16).collect();
        Decision { view: Arc::new(view), step: None, ids, unnamed: 0, heuristic: vec![0.0; n], mode: combat::FLOOR, advice: vec![], like_phase: false }
    }

    #[test]
    fn a_verdict_is_put_on_as_on_phase() {
        const GONE: u16 = u16::MAX;
        // Advice changes no id.
        let (mut d, mut v) = (decision(3), Verdict::default());
        v.lean(1, Why::Idle);
        assert_eq!(d.judged(&v), Judged { open: true, ..Judged::default() });
        assert_eq!((d.ids.as_slice(), d.advice.as_slice()), (&[0, 1, 2][..], &[None, Some(Why::Idle), None][..]));
        // Struck ones go; the reason counts once per option.
        v.strike(0, Why::Loses);
        v.strike(0, Why::Harmful);
        assert_eq!(d.judged(&v), Judged { struck: vec!["loses_now"], open: true, forced: None });
        assert_eq!(d.ids, [GONE, 1, 2]);
        // All struck: nothing is, though it is counted (as on phase).
        let mut d = decision(2);
        v.strike(1, Why::Loses);
        assert!(d.judged(&v).open && d.ids == [0, 1]);
        assert_eq!(d.advice, [None, Some(Why::Idle)]);
        // A forced option is the only one left; one already gone forces nothing.
        let mut d = decision(3);
        v.force(2, Why::Wins);
        assert_eq!((d.judged(&v).forced, d.ids.as_slice(), d.live()), (Some("wins_now"), &[GONE, GONE, 2][..], 1));
        // The advice is written down all the same.
        assert_eq!(d.advice, [None, Some(Why::Idle), None]);
        let mut d = decision(3);
        d.ids[2] = GONE;
        assert_eq!(d.judged(&v).forced, None);
    }
}
