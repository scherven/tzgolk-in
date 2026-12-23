//! The position an option is judged from, and what is different at the end of a
//! line: `mtg_ai::floor`'s `Start` (floor.md 3.1 to 3.5) on this engine's state.
//!
//! Everything is followed by serial, which a card keeps through all zones, as
//! phase's numbers do. A card being cast counts as still where it is cast from
//! (phase moves it when it is paid): asked for a target, the hand holds it, and at
//! the end of the line it is a card spent.
//!
//! phase compares whole states as JSON for what no list of effects names
//! (`differs`). Here every field of the engine's state is named, in
//! [`fields`]: compared, compared elsewhere, or bookkeeping. A test reads
//! the engine's source and wants each field in exactly one of the lists, so that a
//! new one can't go unnoticed. In doubt a field is compared: then a play that does
//! nothing may go unseen, but none is ever called so wrongly.

use antikythera_core::card::{AbilityDef, CardType, CounterKind, Keyword, KeywordSet};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{AltCast, GameObject, GameState, ObjKind, Zone};
use mtg_ai::floor::Effect;
use smallvec::SmallVec;

use super::fields;
use super::super::spent::{traces, Traces};
use crate::cards::{cards, is_ward};
use crate::eng::{self, Serial};
use crate::from_aky::Announced;
use crate::layer::Layer;
use crate::view;

/// A card drawn or found, in the points of `value`. High on purpose: the floor may
/// only strike a trade that is clearly bad, and leaves "a 2/2 for a card" to the seat.
const CARD: f32 = 4.0;

/// What the engine keeps as keywords and phase doesn't: rules a card or an effect puts
/// on a creature. Not counted among its keywords (floor.md 8.6); that they came is
/// seen all the same (`Thing` compares the whole set).
const NO_KEYWORDS: KeywordSet = KeywordSet::NONE
    .with(Keyword::CantAttack)
    .with(Keyword::CantBlock)
    .with(Keyword::MustAttack)
    .with(Keyword::Unblockable)
    .with(Keyword::CantAttackAlone)
    .with(Keyword::CantBlockAlone)
    .with(Keyword::AttacksOnlyAlone)
    .with(Keyword::DoesntUntap)
    .with(Keyword::CantBecomeUntapped)
    .with(Keyword::CantHaveCounters)
    .with(Keyword::MustBlock)
    .with(Keyword::MustBeBlocked)
    .with(Keyword::Lure)
    .with(Keyword::BlockAdditional)
    .with(Keyword::BlockAny)
    .with(Keyword::AttackDespiteDefender)
    .with(Keyword::CantActivate)
    .with(Keyword::CantActivateNonMana)
    .with(Keyword::CantCrew)
    .with(Keyword::UntapsDuringOthers)
    .with(Keyword::MayNotUntap)
    .with(Keyword::CantBeEquipped)
    .with(Keyword::AssignsToughness)
    .with(Keyword::AssignsNegativePower)
    .with(Keyword::StationsToughness)
    .with(Keyword::CantTransform)
    .with(Keyword::CantBeSuspected)
    .with(Keyword::CantBeAttacked)
    .with(Keyword::CantBeBeamedUp)
    .with(Keyword::AssignsAsUnblocked);

/// What is on the battlefield, one that is phased out too (phase leaves it there).
#[derive(Clone, Debug, PartialEq)]
struct Permanent {
    power: i32,
    toughness: i32,
    damage: i32,
    keywords: KeywordSet,
    wards: usize,
    /// How many things are attached to it, and whether it is attached to something.
    attached: usize,
    on: bool,
    creature: bool,
    land: bool,
    /// Treasure, Food, Clue and the like: made to be used up.
    trinket: bool,
    /// A land, or it has an ability for mana.
    source: bool,
}

impl Permanent {
    fn keywords(&self) -> usize {
        self.keywords.difference(NO_KEYWORDS).iter().count() + self.wards
    }
}

/// A card, token, copy or emblem.
#[derive(Clone, Debug)]
struct Thing {
    serial: Serial,
    id: ObjId,
    zone: Zone,
    controller: u8,
    tapped: bool,
    counters: SmallVec<[(CounterKind, u32); 2]>,
    on: Option<Permanent>,
}

impl Thing {
    fn total(&self) -> u32 {
        self.counters.iter().map(|c| c.1).sum()
    }

    fn of_kind(&self, kind: CounterKind) -> u32 {
        self.counters.iter().find(|c| c.0 == kind).map_or(0, |c| c.1)
    }

    /// phase's `Seen::size`.
    fn size(&self) -> i32 {
        self.on.as_ref().map_or(0, |p| p.power + p.toughness - p.damage) + self.of_kind(CounterKind::Loyalty) as i32
    }

    /// Alike as the fingerprint has it: tapping a source of mana is how costs are paid.
    fn same(&self, b: &Thing) -> bool {
        let tapped = |t: &Thing| t.tapped && t.on.as_ref().is_some_and(|p| !p.source);
        // The order they came in says nothing.
        let counters = self.counters.len() == b.counters.len() && self.counters.iter().all(|c| b.counters.contains(c));
        (self.serial, self.zone, self.controller) == (b.serial, b.zone, b.controller) && counters && self.on == b.on && tapped(self) == tapped(b)
    }
}

fn find(all: &[Thing], serial: Serial) -> Option<&Thing> {
    all.binary_search_by_key(&serial, |t| t.serial).ok().map(|k| &all[k])
}

/// All there is but abilities on the stack, by serial.
fn things(s: &GameState) -> Vec<Thing> {
    let chars = s.battlefield_chars();
    let hosts: SmallVec<[ObjId; 16]> = s.battlefield.iter().filter_map(|&id| s.objects[id].attached_to).collect();
    // The numbers are put in order, not the things, which are ten times as large.
    let mut order: Vec<(Serial, ObjId)> = s.objects.iter().filter(|(_, o)| o.kind != ObjKind::Ability).map(|(id, o)| (o.serial, id)).collect();
    order.sort_unstable_by_key(|x| x.0);
    let mut all: Vec<Thing> = Vec::with_capacity(order.len());
    for (serial, id) in order {
        let o = &s.objects[id];
        let zone = if o.zone == Zone::PhasedOut { Zone::Battlefield } else { o.zone };
        let mut counters = o.counters.clone();
        counters.retain(|c| c.1 > 0);
        let on = (zone == Zone::Battlefield).then(|| {
            // The cache holds what is on the battlefield; what is phased out isn't.
            let c = if o.zone == Zone::Battlefield { chars.get(id, o).copied() } else { s.characteristics(id) }.expect("a permanent has characteristics");
            let has = |t| c.types.contains(t);
            let land = has(CardType::Land);
            Permanent {
                power: c.power.into(),
                toughness: c.toughness.into(),
                damage: o.damage as i32,
                keywords: c.keywords,
                wards: c.abilities.iter().filter(|a| matches!(cards().pool.ability(**a), AbilityDef::Triggered(t) if is_ward(t))).count(),
                attached: hosts.iter().filter(|h| **h == id).count(),
                on: o.attached_to.is_some(),
                creature: has(CardType::Creature),
                land,
                trinket: o.kind == ObjKind::Token && has(CardType::Artifact) && !has(CardType::Creature),
                source: land || c.abilities.iter().any(|a| cards().ability(*a).mana_source),
            }
        });
        all.push(Thing { serial, id, zone, controller: o.controller.0, tapped: o.tapped, counters, on });
    }
    all
}

/// A card in exile that waits there to be used: phase keeps the leave to do so on
/// the card.
fn waits(o: &GameObject) -> bool {
    use AltCast::*;
    o.zone == Zone::Exile && (o.cast.adventure() || matches!(o.alt, Foretold | Plotted | Airbent | Suspended | Rebounding | MadnessExiled))
}

/// Effects that last: phase's `transient_continuous_effects`. What gives a card in a graveyard
/// another way to be cast stands in lists of its own here.
fn lasting(s: &GameState) -> usize {
    let given = [&s.granted_flashback, &s.granted_graveyard_cast, &s.granted_graveyard_play, &s.granted_harmonize, &s.granted_embalm];
    s.effects.len() + given.iter().map(|l| l.len()).sum::<usize>()
}

/// Cards in exile that somebody may play or cast: phase's `casting_permissions`.
fn permits(s: &GameState) -> usize {
    let listed = s.exile_casts.iter().flat_map(|x| &x.playable).filter(|p| s.objects.get(p.card).is_some_and(|o| o.zone == Zone::Exile)).count();
    let own = s.players.iter().flat_map(|p| &p.exile).filter(|&&id| may_cast(&s.objects[id])).count();
    listed + own
}

fn may_cast(o: &GameObject) -> bool {
    o.cast.adventure() || matches!(o.alt, AltCast::Foretold | AltCast::Plotted | AltCast::Airbent)
}

fn serials(s: &GameState, ids: &[ObjId]) -> Vec<Serial> {
    ids.iter().map(|&id| s.objects[id].serial).collect()
}

/// `mtg_ai::floor::value` of a game that isn't over.
pub(super) fn worth(s: &GameState, me: u8) -> f32 {
    worth_of(&things(s), s, me)
}

fn worth_of(all: &[Thing], s: &GameState, me: u8) -> f32 {
    let mut v = 0.0;
    for t in all {
        let Some(p) = &t.on else { continue };
        let w = if p.creature {
            (p.power.max(0) + (p.toughness - p.damage).max(0)) as f32
        } else if p.land {
            1.0
        } else {
            2.0
        };
        v += if t.controller == me { w } else { -w };
    }
    for (seat, p) in (0u8..).zip(&s.players) {
        v += if seat == me { 0.5 } else { -0.5 } * p.life as f32;
    }
    v
}

/// The position an option is judged from. Per side: mine first.
pub(super) struct Start<'a> {
    me: u8,
    /// The card cast, or the ability's source.
    skip: Option<Serial>,
    state: &'a GameState,
    things: Vec<Thing>,
    /// Cards in hand, and those with the permanents the player owns; sorted.
    hand: [Vec<Serial>; 2],
    held: [Vec<Serial>; 2],
    lands: usize,
    trinkets: usize,
    permits: usize,
    /// My untapped sources of mana, and my graveyard.
    mana: usize,
    grave: usize,
    /// Nothing else was on the stack: what the option does can be told.
    alone: bool,
    /// Something of the opponent's was.
    threatened: bool,
    /// The question comes up while something resolves: what the rest of it does can't be
    /// told from what the answer does.
    resolving: bool,
}

/// The end of a line, read once.
pub(super) struct After<'a> {
    state: &'a GameState,
    things: Vec<Thing>,
    /// Who won, if the game is over; None in it: nobody.
    over: Option<Option<u8>>,
}

impl<'a> After<'a> {
    pub(super) fn new(state: &'a GameState, over: Option<Option<u8>>) -> After<'a> {
        After { state, things: things(state), over }
    }

    /// Whether the card is on the battlefield.
    pub(super) fn entered(&self, serial: Option<Serial>) -> bool {
        serial.and_then(|s| find(&self.things, s)).is_some_and(|t| t.on.is_some())
    }

    pub(super) fn value(&self, me: u8) -> f32 {
        match self.over {
            Some(winner) => won(winner, me),
            None => worth_of(&self.things, self.state, me),
        }
    }
}

fn libraries_differ(s: &GameState, t: &GameState) -> bool {
    s.players.iter().zip(&t.players).any(|(p, q)| p.library.len() != q.library.len() || p.library.iter().zip(&q.library).any(|(x, y)| s.objects[*x].serial != t.objects[*y].serial))
}

/// Cards of a library were seen or moved, or something was left to chance (a shuffle, a
/// coin, a discard at random): what came of it may be otherwise in another world.
pub(in crate::floor) fn chance(s: &GameState, t: &GameState) -> bool {
    let seen = |x: ObjId, y: ObjId| s.objects[x].revealed != t.objects[y].revealed;
    s.rng != t.rng || libraries_differ(s, t) || s.players.iter().zip(&t.players).any(|(p, q)| p.library.iter().zip(&q.library).any(|(x, y)| seen(*x, *y)))
}

/// `value` of a finished game.
pub(super) fn won(winner: Option<u8>, me: u8) -> f32 {
    match winner {
        Some(w) if w == me => 1e6,
        Some(_) => -1e6,
        None => 0.0,
    }
}

fn mine(all: &[Thing], me: u8, want: impl Fn(&Thing, &Permanent) -> bool) -> usize {
    all.iter().filter(|t| t.controller == me).filter(|t| t.on.as_ref().is_some_and(|p| want(t, p))).count()
}

fn mana(all: &[Thing], me: u8) -> usize {
    mine(all, me, |t, p| !t.tapped && p.source)
}

impl<'a> Start<'a> {
    /// `world` at the question judged.
    pub(super) fn new(world: &'a Layer, me: u8, subject: Option<view::Id>) -> Start<'a> {
        let s = eng::shown(&world.engine);
        let announced = Announced::of(s);
        let resolving = eng::resolving(&world.engine);
        // Phase puts an ability on the stack when it is paid for, and takes off what resolves.
        let others = || s.stack.iter().copied().filter(|&id| Some(id) != resolving && Some(id) != announced.ability);
        let seats = [me, 1 - me];
        let from = |zone: view::Zone| announced.spell.filter(|(_, z)| *z == zone).map(|(id, _)| &s.objects[id]);
        let hand = seats.map(|p| {
            let mut h = serials(s, &s.players[usize::from(p)].hand);
            h.extend(from(view::Zone::Hand).filter(|o| o.owner.0 == p).map(|o| o.serial));
            h.sort_unstable();
            h
        });
        let things = things(s);
        let mut held = hand.clone();
        for t in things.iter().filter(|t| t.on.is_some()) {
            held[usize::from(s.objects[t.id].owner.0 != me)].push(t.serial);
        }
        held.iter_mut().for_each(|h| h.sort_unstable());
        Start {
            me,
            skip: subject.and_then(|id| world.object(s, id)).and_then(|id| eng::serial(s, id)),
            hand,
            held,
            lands: mine(&things, me, |_, p| p.land),
            trinkets: mine(&things, me, |_, p| p.trinket),
            permits: permits(s) + usize::from(from(view::Zone::Exile).is_some()),
            mana: mana(&things, me),
            grave: s.players[usize::from(me)].graveyard.len() + usize::from(from(view::Zone::Graveyard).is_some_and(|o| o.owner.0 == me)),
            alone: others().next().is_none(),
            resolving: resolving.is_some(),
            threatened: others().any(|id| s.objects[id].controller != PlayerId(me)),
            state: s,
            things,
        }
    }

    pub(super) fn skip(&self) -> Option<Serial> {
        self.skip
    }

    pub(super) fn alone(&self) -> bool {
        self.alone
    }

    /// Cards player `k` (0 me) has more than at the start, less those it gave up; a
    /// permanent back in hand is no new card.
    fn cards(&self, a: &After, k: usize) -> usize {
        let seat = if k == 0 { self.me } else { 1 - self.me };
        let mut hand = serials(a.state, &a.state.players[usize::from(seat)].hand);
        hand.sort_unstable();
        let new = hand.iter().filter(|c| self.held[k].binary_search(c).is_err()).count();
        let lost = self.hand[k].iter().filter(|c| Some(**c) != self.skip && hand.binary_search(c).is_err()).count();
        new.saturating_sub(lost)
    }

    /// `value`, and what makes a trade worth making: cards and lands gained. Trinkets
    /// used up cost nothing; cards the opponent draws count a little.
    pub(super) fn score(&self, a: &After) -> f32 {
        let lands = mine(&a.things, self.me, |_, p| p.land).saturating_sub(self.lands);
        let used = self.trinkets.saturating_sub(mine(&a.things, self.me, |_, p| p.trinket));
        // A card I may play from exile is a card.
        let cards = self.cards(a, 0) + permits(a.state).saturating_sub(self.permits);
        a.value(self.me) + CARD * cards as f32 - 1.5 * self.cards(a, 1) as f32 + lands as f32 + 2.0 * used as f32
    }

    /// What changed besides the cost. Seen: anything on the table, damage prevention once
    /// there are attackers, what the ability did for its own source. Hidden: a library
    /// was looked through or put in order (what was found depends on cards the seat
    /// can't see), or something changed that shows on no card. In the middle of a
    /// resolution always at least that, as on phase, whose state then holds what resolves:
    /// so declining an offer is never called nothing.
    pub(super) fn effect(&self, a: &After) -> Effect {
        if !self.alone {
            return Effect::None;
        }
        let (s, t) = (self.state, a.state);
        let attacked = t.combat.as_ref().is_some_and(|c| !c.attackers.is_empty()) || self.threatened;
        let more_shields = t.replacements.len() > s.replacements.len();
        // Tapping my sources of mana is a cost, untapping one an effect.
        let untaps = self.things.iter().any(|b| b.controller == self.me && b.on.is_some() && b.tapped && find(&a.things, b.serial).is_some_and(|n| n.on.is_some() && !n.tapped));
        if self.shows(a) || untaps || (attacked && more_shields) || self.source_better(a) {
            Effect::Seen
        } else if self.resolving || self.libraries_differ(a) || self.differs(a) {
            Effect::Hidden
        } else if more_shields {
            Effect::Shield
        } else {
            Effect::None
        }
    }

    /// phase's fingerprint isn't the same.
    fn shows(&self, a: &After) -> bool {
        let (s, t) = (self.state, a.state);
        let newest = |s: &GameState| s.effects.iter().map(|e| e.timestamp).max();
        let game = |s: &GameState| (s.turn_number, s.step, s.delayed_triggers.len(), lasting(s), newest(s));
        let seats = |s: &GameState| s.players.iter().map(|p| (p.life, p.poison, p.library.len())).collect::<SmallVec<[_; 2]>>();
        // Hands go by what lies in them: every card is among the things.
        let alike = || {
            let mut there = a.things.iter().filter(|x| Some(x.serial) != self.skip);
            let mut here = self.things.iter().filter(|x| Some(x.serial) != self.skip);
            loop {
                match (here.next(), there.next()) {
                    (None, None) => return true,
                    (Some(x), Some(y)) if x.same(y) => {}
                    _ => return false,
                }
            }
        };
        a.over.is_some() || game(s) != game(t) || seats(s) != seats(t) || !alike()
    }

    /// Something the ability did for its own source: costs only tap it, take counters off
    /// it or put it away (CR 602.2b; adding loyalty is a cost too, 606.4, but one worth
    /// paying).
    fn source_better(&self, a: &After) -> bool {
        let Some((was, now)) = self.skip.and_then(|s| Some((find(&self.things, s)?, find(&a.things, s)?))) else { return false };
        // Not only on the battlefield: a creature's size is there in every zone.
        let size = |s: &GameState, t: &Thing| t.on.as_ref().map(|p| p.power + p.toughness).or_else(|| s.characteristics(t.id).map(|c| i32::from(c.power) + i32::from(c.toughness))).unwrap_or(0);
        now.total() > was.total()
            || now.of_kind(CounterKind::Loyalty) > was.of_kind(CounterKind::Loyalty)
            || size(a.state, now) > size(self.state, was)
            // Untapping takes one of these off instead (CR 122.1d).
            || (now.of_kind(CounterKind::Stun) < was.of_kind(CounterKind::Stun) && now.zone == was.zone)
            || (now.zone != was.zone && matches!(now.zone, Zone::Battlefield | Zone::Hand))
    }

    fn libraries_differ(&self, a: &After) -> bool {
        libraries_differ(self.state, a.state)
    }

    pub(super) fn chance(&self, a: &After) -> bool {
        chance(self.state, a.state)
    }

    pub(super) fn traces(&self, a: &After) -> Traces {
        traces(self.state, a.state, self.me)
    }

    /// Anything else that isn't known to be a cost or bookkeeping.
    fn differs(&self, a: &After) -> bool {
        let (s, t) = (self.state, a.state);
        fields::state(s, t)
            || s.players.iter().zip(&t.players).any(|(p, q)| fields::player(p, q))
            || self.things.iter().any(|x| {
                let Some(y) = find(&a.things, x.serial) else { return false };
                let (o, n) = (&s.objects[x.id], &t.objects[y.id]);
                // A card that moved shows, and the one used moved as its cost.
                waits(o) != waits(n) || (x.zone == y.zone && fields::object(o, n))
            })
    }

    /// Whether anything at all changed for the better for the seat: then a lower score is
    /// the price of a trade, not a plain loss. What can't be read as better or worse (a
    /// trigger to come, an effect that lasts but shows on no permanent) counts as better.
    pub(super) fn gains(&self, a: &After) -> bool {
        let (s, t) = (self.state, a.state);
        let (me, opp) = (usize::from(self.me), usize::from(1 - self.me));
        let (p, q) = (&s.players, &t.players);
        if t.delayed_triggers.len() > s.delayed_triggers.len()
            || self.libraries_differ(a)
            || permits(t) > self.permits
            || self.cards(a, 0) > 0
            || q[opp].hand.len() < self.hand[1].len()
            || q[me].life > p[me].life
            || q[opp].life < p[opp].life
            || q[opp].poison > p[opp].poison
        {
            return true;
        }
        let mut shows = false;
        for x in self.things.iter() {
            let Some(was) = &x.on else { continue };
            let mine = x.controller == self.me;
            let Some((y, now)) = find(&a.things, x.serial).and_then(|y| Some((y, y.on.as_ref()?))) else {
                if !mine {
                    return true;
                }
                shows = true;
                continue;
            };
            let still = y.controller == self.me;
            let row = |t: &Thing, p: &Permanent| (t.tapped, t.size(), t.total(), p.keywords(), p.attached);
            let ((tapped, size, counters, keywords, attached), (tapped2, size2, counters2, keywords2, attached2)) = (row(x, was), row(y, now));
            let up = size2 > size || counters2 > counters || keywords2 > keywords || (tapped && !tapped2);
            let down = size2 < size || keywords2 < keywords || (tapped2 && !tapped) || (attached2 > attached && size2 <= size);
            if (still && !mine) || (mine && still && Some(x.serial) != self.skip && up) || (!mine && !still && down) {
                return true;
            }
            // Tapping my own is how costs are paid.
            shows |= up || (down && !(mine && tapped2 && size2 == size && keywords2 == keywords));
        }
        // An Aura is worth what it does to the creature it is on.
        let new = |y: &Thing| find(&self.things, y.serial).is_none_or(|x| x.on.is_none());
        if a.things.iter().any(|y| y.controller == self.me && y.on.as_ref().is_some_and(|p| !p.on) && new(y)) {
            return true;
        }
        lasting(t) > lasting(s) && !shows
    }

    /// Whether the card used lies in a graveyard or in exile now and didn't before.
    pub(super) fn leaves(&self, a: &After) -> bool {
        let at = |all: &[Thing]| self.skip.and_then(|s| find(all, s)).map(|t| t.zone).filter(|z| matches!(z, Zone::Graveyard | Zone::Exile));
        at(&a.things).is_some() && at(&a.things) != at(&self.things)
    }

    /// Whether it cost something the score doesn't show: mana, cards from hand or
    /// graveyard, counters.
    pub(super) fn paid(&self, a: &After) -> bool {
        let me = usize::from(self.me);
        let in_hand = |c: Serial| find(&a.things, c).is_some_and(|t| t.zone == Zone::Hand && a.state.objects[t.id].owner.0 == self.me);
        let fewer = |x: &Thing| x.controller == self.me && x.on.is_some() && find(&a.things, x.serial).is_some_and(|y| y.on.is_some() && y.total() < x.total());
        self.hand[0].iter().any(|c| !in_hand(*c)) || self.things.iter().any(fewer) || mana(&a.things, self.me) < self.mana || a.state.players[me].graveyard.len() < self.grave
    }
}
