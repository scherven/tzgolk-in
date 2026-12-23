//! Reads a [`View`] off the engine. The rules of what a view says are in
//! `view.rs`; the field by field recipe is in inputs.md 2 and 4.1,
//! engine-state.md 2 and 3 and combat.md 5.
//!
//! Always from `eng::shown`. One pass over the battlefield; `battlefield_chars`
//! once. Ids are made by `Layer::id`. What `me` may not see never enters: a face-down
//! card it can't look at has the name "Hidden Card", no types, no keys and no
//! numbers, as in phase's filtered state; the opponent's hand isn't in `objs`
//! (but for a card shown at this question). `tests/reader.rs` deals the hidden
//! cards anew and wants the same view.

use std::sync::Arc;

use antikythera_core::card::{AbilityDef, CardType, CounterKind, Keyword, KeywordSet, Modification, Subtype, TypeSet};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{Affected, AltCast, Characteristics, Flow, GameObject, GameState, ObjKind, Target, Zone as Z};
use smallvec::SmallVec;

use crate::act::Act;
use crate::cards::{basic_types, cards, Cards, Counted};
use crate::eng;
use crate::layer::Layer;
use crate::names::Name;
use crate::view::{creature_order, Ask, Attacker, Combat, Declare, Entry, Id, Keys, Obj, Player, Split, Types, View, Zone};
use crate::waiting::Waiting;

/// The view of the seat asked at the open question, its options
/// `Layer::options`; `deck` is the seat's own. It reads the layer alone, so two layers
/// in the same position give the same view whatever was read before.
///
/// - `ask.waiting`, `ask.before`, `ask.mulligans`, `ask.split` from the decision
///   and `Layer::memory` (`split`: `eng::damage_question`).
/// - `declare` at DeclareAttackers and DeclareBlockers ([`declare`]).
/// - Objects named by options but hidden otherwise (a library card found) are
///   added with their true zone.
/// - `order` by `view::creature_order`, once.
/// - From the command zone only emblems (`ObjKind::Emblem`): a token being made
///   sits there too while something about it is asked.
/// - The stack without an activated ability being announced and without what is
///   resolving (`eng::resolving`: that entry and no other; it need not be the last,
///   since abilities may trigger meanwhile, and at a legend rule there is none); a card being announced counts in the zone it came from as well.
pub fn view(layer: &Layer, deck: &Arc<Vec<(Name, u32)>>) -> View {
    let waiting = layer.waiting();
    let declares = matches!(waiting, Waiting::DeclareAttackers | Waiting::DeclareBlockers);
    read(layer, waiting, if declares { Vec::new() } else { layer.options().iter().map(|o| o.act.clone()).collect() }, deck)
}

/// [`view`] with the question's name and options given.
pub fn read(layer: &Layer, waiting: Waiting, options: Vec<Act>, deck: &Arc<Vec<(Name, u32)>>) -> View {
    let state = eng::shown(&layer.engine);
    let me = eng::seat(&layer.engine).expect("a seat is asked");
    let look = Look::new(layer, state, me);
    let announced = Announced::of(state);
    let resolving = eng::resolving(&layer.engine);

    // The cards first by number alone, so that they are made in their order.
    let mut all: SmallVec<[(Id, ObjId); 96]> = SmallVec::new();
    let mut add = |id: ObjId| all.push((look.id(id), id));
    state.battlefield.iter().for_each(|&id| add(id));
    state.phased_out.iter().for_each(|p| add(p.id));
    state.emblems.iter().for_each(|&id| add(id));
    state.stack.iter().filter(|&&id| state.objects[id].kind != ObjKind::Ability).for_each(|&id| add(id));
    for (seat, p) in state.players.iter().enumerate() {
        p.graveyard.iter().chain(&p.exile).for_each(|&id| add(id));
        if seat == usize::from(me) {
            p.hand.iter().for_each(|&id| add(id));
        }
    }

    all.sort_unstable_by_key(|x| x.0);
    all.dedup_by_key(|x| x.0);
    if waiting == Waiting::ChooseLegend {
        // A token or a copy of a spell that has left ceases to be together with this rule
        // (CR 704.3): phase has let it go, the engine asks first.
        all.retain(|x| {
            let o = &state.objects[x.1];
            o.kind != ObjKind::Token && !o.cast.copy() || !matches!(o.zone, Z::Hand | Z::Graveyard | Z::Exile)
        });
    }
    let mut objs: Vec<Obj> = Vec::with_capacity(all.len() + 8);
    objs.extend(all.iter().map(|&(_, id)| look.object(id)));

    let mut players = [Player::default(); 2];
    for (p, q) in players.iter_mut().zip(&state.players) {
        *p = Player { life: q.life, poison: q.poison, library: q.library.len() as u32, hand: q.hand.len() as u32, graveyard: q.graveyard.len() as u32 };
    }
    if let Some((id, zone)) = announced.spell {
        // phase leaves the card where it comes from until all is paid.
        let owner = state.objects[id].owner.0;
        let p = &mut players[usize::from(owner)];
        match zone {
            Zone::Hand => p.hand += 1,
            Zone::Graveyard => p.graveyard += 1,
            Zone::Library => p.library += 1,
            _ => {}
        }
        let k = objs.binary_search_by_key(&look.id(id), |o| o.id).expect("a card on the stack is in the list");
        objs[k] = look.make(id, &state.objects[id], &state.characteristics(id).expect("an object of the state"), zone);
        if matches!(zone, Zone::Graveyard | Zone::Exile) {
            // As it lay there: under a number of its own in the engine, by which an effect let
            // it be cast, and with the counters it had.
            let (was, last) = state.lki.iter().find(|(_, l)| l.moved_to == Some(id)).expect("a card just moved is remembered");
            objs[k].usable_there |= look.given_way(*was);
            objs[k].counters = last.object.counters(CounterKind::Any);
            // The permission is gone already; only what a stash counter lets one do
            // (Tinybones, Bauble Burglar) is no permission of the card's own.
            objs[k].permitted = zone == Zone::Exile && last.object.counters(CounterKind::Stash) == 0;
        }
    }

    if resolving.is_none() && layer.engine.mid_decision() {
        // A land played from exile, its "as this enters" asked: still there in both, but
        // under a new number in the engine, without what it had under the old one.
        let before = layer.engine.state();
        for o in objs.iter_mut().filter(|o| o.zone == Zone::Exile) {
            let (id, was) = (layer.object(state, o.id), layer.object(before, o.id));
            if let Some(was) = was.filter(|was| Some(*was) != id && before.objects[*was].zone == Z::Exile) {
                o.counters = before.objects[was].counters(CounterKind::Any);
                o.permitted = permitted(before, was, &before.objects[was]);
            }
        }
    }

    let declares = matches!(waiting, Waiting::DeclareAttackers | Waiting::DeclareBlockers);
    // "Exile the top two cards, choose one of them": the engine asks before it exiles
    // them, phase and the rules after.
    let exiles_first = resolving.and_then(|id| state.objects[id].ability).is_some_and(|a| cards().ability(a.ability).exiles_first);
    // Cards that only an option names: found, looked at, shown from a hand.
    let mut missing: SmallVec<[Id; 16]> = SmallVec::new();
    for id in options.iter().flat_map(|a| a.named()) {
        if objs.binary_search_by_key(&id, |o| o.id).is_err() && !missing.contains(&id) {
            missing.push(id);
        }
    }
    let mut stack = Vec::with_capacity(state.stack.len());
    for &id in &state.stack {
        if Some(id) == resolving || announced.ability == Some(id) {
            continue;
        }
        let o = &state.objects[id];
        let source = o.ability.map_or(Some(id), |a| state.current_object(a.source));
        // The source may lie where `me` can't look, in the opponent's hand or a library:
        // then it is no card of the view, and "Hidden Card" by name, unless this very
        // question shows it (put on top, and then surveil).
        let shown = source.is_some_and(|s| missing.contains(&look.id(s)));
        let known = source.filter(|&s| shown || !look.is_hidden(&state.objects[s]));
        stack.push(Entry { controller: o.controller.0, source: known.map(|s| look.id(s)), name: source.map(|s| if shown { look.true_name(s, &state.objects[s]) } else { look.name(s) }) });
    }

    for id in missing {
        let object = layer.object(state, id).expect("an option names an object of the state");
        let at = &state.objects[object];
        let o = if exiles_first && at.zone == Z::Library {
            players[at.owner.index()].library -= 1;
            look.make(object, at, &state.characteristics(object).expect("an object of the state"), Zone::Exile)
        } else if look.is_hidden(at) {
            // It is shown to `me` by the question.
            look.open(object)
        } else {
            look.object(object)
        };
        let k = objs.binary_search_by_key(&id, |o| o.id).expect_err("not there yet");
        objs.insert(k, o);
    }

    let order = creature_order(&objs);
    let declare = declares.then(|| look.declare(&objs, &order));
    let split = matches!(waiting, Waiting::AssignCombatDamage | Waiting::AssignBlockerDamage).then(|| look.split());
    let memory = &layer.memory;
    View {
        me,
        turn: state.turn_number.max(1),
        active: state.active_player.0,
        step: if state.turn_number == 0 { crate::view::Step::Untap } else { step(state.step) },
        players,
        objs,
        order,
        stack,
        combat: look.combat(),
        ask: Ask {
            waiting,
            before: memory.before.filter(|_| waiting == Waiting::TargetSelection),
            mulligans: if waiting == Waiting::MulliganDecision { memory.mulligans[usize::from(me)] } else { 0 },
            split,
        },
        options,
        declare,
        deck: deck.clone(),
        opp_hand: opp_hand(layer, me),
    }
}

/// What is being announced (cast or activated) at the open question, targets, modes
/// or costs still to choose.
#[derive(Default)]
pub(crate) struct Announced {
    /// A card being cast, and the zone it comes from, where phase still has it.
    pub spell: Option<(ObjId, Zone)>,
    /// An activated ability, which phase puts on the stack only when it is paid.
    pub ability: Option<ObjId>,
}

impl Announced {
    pub(crate) fn of(state: &GameState) -> Announced {
        let id = match state.flow {
            Flow::Casting { spell, .. }
            | Flow::ChoosingMode { spell, .. }
            | Flow::ChoosingX { spell, .. }
            | Flow::ChoosingKicker { spell }
            | Flow::ChoosingGift { spell }
            | Flow::ChoosingAdditional { spell }
            | Flow::ChoosingBuyback { spell }
            | Flow::ChoosingOffspring { spell }
            | Flow::ChoosingBargain { spell }
            | Flow::ChoosingCasualty { spell }
            | Flow::ChoosingMultikicker { spell }
            | Flow::ChoosingReplicate { spell }
            | Flow::ChoosingTeamwork { spell }
            | Flow::ChoosingOptionalCost { spell }
            | Flow::ChoosingConspire { spell, .. }
            | Flow::ChoosingPhyrexian { spell, .. }
            | Flow::ChoosingSplice { spell }
            | Flow::ChoosingHandExile { spell } => spell,
            _ => return Announced::default(),
        };
        let Some(o) = state.objects.get(id) else { return Announced::default() };
        match o.ability {
            // A trigger choosing its targets is on the stack in both engines.
            Some(a) => Announced { spell: None, ability: matches!(cards().pool.ability(a.ability), AbilityDef::Activated(_)).then_some(id) },
            None => {
                // A copy choosing new targets comes from nowhere.
                let from = o.cast.cast_from().filter(|_| !o.cast.copy()).map(|z| match z {
                    Z::Hand => Zone::Hand,
                    Z::Graveyard => Zone::Graveyard,
                    Z::Library => Zone::Library,
                    _ => Zone::Exile,
                });
                Announced { spell: from.map(|z| (id, z)), ability: None }
            }
        }
    }
}

/// The opponent's true hand as the layer has it now, sorted by text (`View::opp_hand`).
/// The only reader of cards hidden from `me`.
pub fn opp_hand(layer: &Layer, me: u8) -> Vec<Name> {
    let (state, table) = (eng::shown(&layer.engine), cards());
    let mut out: Vec<Name> = state.players[usize::from(1 - me)].hand.iter().map(|&id| table.card(state.objects[id].card).name).collect();
    // A card they are casting still counts as in it.
    if let Some((id, Zone::Hand)) = Announced::of(state).spell {
        if state.objects[id].owner.0 != me {
            out.push(table.card(state.objects[id].card).name);
        }
    }
    out.sort_unstable_by_key(|n| n.text);
    out
}

/// phase's step for the engine's: both combat damage steps are one.
pub fn step(s: antikythera_core::turn::Step) -> crate::view::Step {
    use crate::view::Step as V;
    use antikythera_core::turn::Step as S;
    match s {
        S::Untap => V::Untap,
        S::Upkeep => V::Upkeep,
        S::Draw => V::Draw,
        S::PrecombatMain => V::PreCombatMain,
        S::BeginningOfCombat => V::BeginCombat,
        S::DeclareAttackers => V::DeclareAttackers,
        S::DeclareBlockers => V::DeclareBlockers,
        S::FirstStrikeDamage | S::CombatDamage => V::CombatDamage,
        S::EndOfCombat => V::EndCombat,
        S::PostcombatMain => V::PostCombatMain,
        S::End => V::End,
        S::Cleanup => V::Cleanup,
    }
}

/// One object of `state` as `me` sees it.
pub fn object(layer: &Layer, state: &GameState, id: ObjId, me: u8) -> Obj {
    Look::new(layer, state, me).object(id)
}

/// The attack or block to declare (`View::declare`): whom each creature may
/// attack or block taken by itself, and who could stop whom. combat.md 4.1, 5.2,
/// 5.3. `needs`: when blocking `eng::min_blockers` above 1, when attacking 2 for
/// menace alone, as phase has it.
pub fn declare(layer: &Layer) -> Declare {
    let state = eng::shown(&layer.engine);
    let look = Look::new(layer, state, eng::seat(&layer.engine).expect("a seat is asked"));
    let mut objs: Vec<Obj> = state.battlefield.iter().map(|&id| look.object(id)).collect();
    objs.sort_unstable_by_key(|o| o.id);
    let order = creature_order(&objs);
    look.declare(&objs, &order)
}

/// Someone may cast or play it from exile.
fn permitted(state: &GameState, id: ObjId, o: &GameObject) -> bool {
    matches!(o.alt, AltCast::Foretold | AltCast::Plotted | AltCast::Airbent) || state.exile_casts.as_ref().is_some_and(|x| x.playable.iter().any(|p| p.card == id))
}

/// A state as one seat looks at it.
struct Look<'a> {
    layer: &'a Layer,
    state: &'a GameState,
    table: &'static Cards,
    me: PlayerId,
    /// What each attached permanent is on.
    hosts: SmallVec<[ObjId; 8]>,
    /// "Can't be blocked this turn" and the like, said by something that has resolved: of
    /// which object (None: of all that have it now), and what. See [`RULES`].
    told: SmallVec<[(Option<ObjId>, KeywordSet); 4]>,
}

/// What the engine keeps with the keywords and phase as a static ability. Said by an Aura or
/// Equipment it is an ability of that one alone, in both; said by something that has resolved
/// phase writes it on the creature.
const RULES: KeywordSet = KeywordSet::NONE
    .with(Keyword::CantAttack).with(Keyword::CantBlock).with(Keyword::MustAttack).with(Keyword::MustBlock).with(Keyword::MustBeBlocked).with(Keyword::Lure)
    .with(Keyword::Unblockable).with(Keyword::CantAttackAlone).with(Keyword::CantBlockAlone).with(Keyword::AttackDespiteDefender).with(Keyword::DoesntUntap)
    .with(Keyword::CantBecomeUntapped).with(Keyword::CantActivate).with(Keyword::CantActivateNonMana).with(Keyword::BlockAdditional).with(Keyword::BlockAny);

/// [`Look::told`]: nearly always nothing.
fn told(state: &GameState) -> SmallVec<[(Option<ObjId>, KeywordSet); 4]> {
    let mut out = SmallVec::new();
    for e in &state.effects {
        for k in e.parts.iter().filter_map(|p| if let Modification::AddKeywords(k) = p { Some(*k) } else { None }).filter(|k| k.intersects(RULES)) {
            match &e.affected {
                Affected::Objects(ids) => out.extend(ids.iter().map(|id| (Some(*id), k))),
                Affected::Filter { .. } => out.push((None, k)),
            }
        }
    }
    out
}

/// The engine's keywords by our bits.
const KEYS: [(Keyword, u16); 13] = [
    (Keyword::Flying, Keys::FLYING), (Keyword::FirstStrike, Keys::FIRST_STRIKE), (Keyword::DoubleStrike, Keys::DOUBLE_STRIKE),
    (Keyword::Deathtouch, Keys::DEATHTOUCH), (Keyword::Lifelink, Keys::LIFELINK), (Keyword::Vigilance, Keys::VIGILANCE), (Keyword::Trample, Keys::TRAMPLE),
    (Keyword::Reach, Keys::REACH), (Keyword::Indestructible, Keys::INDESTRUCTIBLE), (Keyword::Defender, Keys::DEFENDER), (Keyword::Menace, Keys::MENACE),
    (Keyword::Infect, Keys::INFECT), (Keyword::Flash, Keys::FLASH),
];

const TYPES: [(CardType, u8); 8] = [
    (CardType::Land, Types::LAND), (CardType::Creature, Types::CREATURE), (CardType::Artifact, Types::ARTIFACT), (CardType::Enchantment, Types::ENCHANTMENT),
    (CardType::Planeswalker, Types::PLANESWALKER), (CardType::Instant, Types::INSTANT), (CardType::Sorcery, Types::SORCERY), (CardType::Battle, Types::BATTLE),
];

fn keys(k: KeywordSet) -> Keys {
    Keys(KEYS.iter().filter(|x| k.contains(x.0)).map(|x| x.1).sum())
}

fn types(t: TypeSet) -> Types {
    Types(TYPES.iter().filter(|x| t.contains(x.0)).map(|x| x.1).sum())
}

/// phase has no zone for what is phased out: it stays on the battlefield.
fn zone(z: Z) -> Zone {
    match z {
        Z::Library => Zone::Library,
        Z::Hand => Zone::Hand,
        Z::Battlefield | Z::PhasedOut => Zone::Battlefield,
        Z::Graveyard => Zone::Graveyard,
        Z::Stack => Zone::Stack,
        Z::Exile => Zone::Exile,
        Z::Command => Zone::Command,
    }
}

impl<'a> Look<'a> {
    fn new(layer: &'a Layer, state: &'a GameState, me: u8) -> Look<'a> {
        let hosts = state.battlefield.iter().filter_map(|&id| state.objects[id].attached_to).collect();
        Look { layer, state, table: cards(), me: PlayerId(me), hosts, told: told(state) }
    }

    fn id(&self, id: ObjId) -> Id {
        self.layer.id(self.state, id).expect("an object of the state")
    }

    /// It lies where `me` can't look, but for what a question shows.
    fn is_hidden(&self, o: &GameObject) -> bool {
        o.zone == Z::Library || o.zone == Z::Hand && o.owner != self.me
    }

    /// The name phase shows `me`.
    fn name(&self, id: ObjId) -> Name {
        let o = &self.state.objects[id];
        if self.is_hidden(o) || o.exiled_face_down() && !self.state.visible_to(self.me, id) {
            return self.table.hidden;
        }
        self.true_name(id, o)
    }

    /// The same for a card `me` is shown.
    fn true_name(&self, id: ObjId, o: &GameObject) -> Name {
        let (state, table) = (self.state, self.table);
        if o.kind == ObjKind::Emblem {
            return table.emblem;
        }
        let there = zone(o.zone) == Zone::Battlefield;
        if there && table.pool.is_face_down(o.def) {
            return state.face_down_card_for(self.me, id).map_or(table.hidden, |c| table.card(c).name);
        }
        if state.renamed && o.zone == Z::Battlefield {
            return table.name(state.characteristics(id).expect("a permanent").name);
        }
        if let Some(x) = o.except {
            if table.pool.get(x).copy_except.as_ref().is_some_and(|c| c.own_name) {
                return table.card(x).full;
            }
        }
        let card = table.card(o.def);
        if there { card.full } else { card.name }
    }

    fn object(&self, id: ObjId) -> Obj {
        let o = &self.state.objects[id];
        if self.is_hidden(o) || o.exiled_face_down() && !self.state.visible_to(self.me, id) {
            return Obj {
                token: o.kind == ObjKind::Token, face_down: o.exiled_face_down(), permitted: o.zone == Z::Exile && permitted(self.state, id, o),
                ..Obj::plain(self.id(id), self.table.hidden, zone(o.zone), o.owner.0)
            };
        }
        self.open(id)
    }

    /// An object whose card `me` may look at (or whose face-down side it sees).
    fn open(&self, id: ObjId) -> Obj {
        let state = self.state;
        let o = &state.objects[id];
        if o.zone == Z::Battlefield {
            let chars = state.battlefield_chars();
            self.make(id, o, chars.get(id, o).expect("a permanent has characteristics"), Zone::Battlefield)
        } else {
            self.make(id, o, &state.characteristics(id).expect("an object of the state"), zone(o.zone))
        }
    }

    /// `at`: where the view has it.
    fn make(&self, id: ObjId, o: &GameObject, c: &Characteristics, at: Zone) -> Obj {
        let (state, table) = (self.state, self.table);
        let (there, types) = (at == Zone::Battlefield, types(c.types));
        let name = self.true_name(id, o);
        let (mut fight_trigger, mut activates, mut rule, mut elsewhere) = (false, false, there && table.card(o.def).rule && self.keeps_its_text(o, c), false);
        for a in c.abilities.iter().map(|a| table.ability(*a)) {
            fight_trigger |= a.fight_trigger;
            activates |= a.activates;
            rule |= a.rule && !(a.rule_not_on_land && types.has(Types::LAND)) && !(a.rule_not_on_token && o.kind == ObjKind::Token);
            elsewhere |= a.elsewhere;
        }
        // A spell's effect that waits for something to happen to this very object: "prevent
        // all combat damage that would be dealt to it", "if it would die, exile it instead".
        rule |= self.told.iter().any(|(of, k)| of.map_or_else(|| RULES.intersects(k.difference(k.difference(c.keywords))), |of| of == id));
        rule |= !types.has(Types::LAND) && state.replacements.iter().any(|r| r.target == Some(Target::Object(id)));
        let (mut power, mut toughness) = (c.power.into(), c.toughness.into());
        if at != Zone::Battlefield && table.card(o.def).counted == Counted::TheirGraveyard {
            // In hand, exile and library phase leaves it at what is printed, 0; the engine
            // counts in every zone (CR 604.3).
            let owner = if at == Zone::Stack { o.controller } else { o.owner };
            let counts = matches!(at, Zone::Graveyard | Zone::Stack);
            power = if counts { state.players[1 - owner.index()].graveyard.len() as i32 } else { 0 };
            toughness = power;
        }
        let laid_by = matches!(at, Zone::Graveyard | Zone::Exile);
        Obj {
            id: self.id(id),
            name,
            zone: at,
            owner: o.owner.0,
            controller: if there || at == Zone::Stack { o.controller.0 } else { o.owner.0 },
            types,
            keys: keys(c.keywords),
            basics: name.basic | basic_types(c),
            aura: c.has_subtype(Subtype::AURA),
            power,
            toughness,
            damage: o.damage,
            loyalty: if there && types.has(Types::PLANESWALKER) { o.counters(CounterKind::Loyalty) } else { 0 },
            counters: o.counters(CounterKind::Any),
            attachments: self.hosts.iter().filter(|h| **h == id).count() as u32,
            mana_value: if state.no_mana_cost_copy(o) { 0 } else { table.card(o.def).mana_value },
            tapped: o.tapped,
            sick: there && !o.controlled_since_turn_start,
            token: o.kind == ObjKind::Token || o.cast.copy(),
            face_down: there && table.pool.is_face_down(o.def) || o.exiled_face_down(),
            fight_trigger,
            pinned: o.zone == Z::Battlefield && types.has(Types::CREATURE) && eng::attack_bars(state, id).rule,
            activates: there && activates,
            rule: there && rule,
            usable_there: laid_by && (elsewhere || table.card(o.def).usable_there || self.given_way(id)),
            permitted: at == Zone::Exile && permitted(self.state, id, o),
        }
    }

    /// It hasn't lost all abilities. Told by what is printed on it and still there, so
    /// only for a card with an ability or keyword that shows (`tests/tables.rs`: all with
    /// `CardInfo::rule`).
    fn keeps_its_text(&self, o: &GameObject, c: &Characteristics) -> bool {
        let Some(printed) = &self.table.pool.get(o.def).printed else { return true };
        printed.abilities.iter().any(|a| c.abilities.contains(a)) || printed.keywords.intersects(c.keywords)
    }

    /// An effect gave it a way to be used from the graveyard.
    fn given_way(&self, id: ObjId) -> bool {
        let s = self.state;
        [&s.granted_flashback, &s.granted_harmonize, &s.granted_embalm].iter().any(|l| l.contains(&id))
    }

    fn combat(&self) -> Option<Combat> {
        let c = self.state.combat.as_ref()?;
        let up = |ids: &mut dyn Iterator<Item = ObjId>| {
            let mut out: Vec<Id> = ids.map(|id| self.id(id)).collect();
            out.sort_unstable();
            out.dedup();
            out
        };
        let mut attackers: Vec<Attacker> = c.attackers.iter().map(|a| Attacker {
            id: self.id(a.id),
            at: if let Target::Object(at) = a.attacking { self.layer.id(self.state, at) } else { None },
            blocked: a.blocked,
            blockers: up(&mut a.blockers.iter().copied()),
        }).collect();
        attackers.sort_unstable_by_key(|a| a.id);
        // One whose attacker has left still blocks.
        let there = |id: &ObjId| self.state.objects.get(*id).is_some_and(|o| o.zone == Z::Battlefield);
        let blockers = up(&mut c.attackers.iter().chain(&c.left_attackers).flat_map(|a| a.blockers.iter().copied()).filter(there));
        let blocks_declared = !attackers.is_empty() && step(self.state.step) >= crate::view::Step::DeclareBlockers && !matches!(self.state.flow, Flow::DeclareBlockers { .. });
        Some(Combat { attackers, blockers, blocks_declared })
    }

    fn split(&self) -> Split {
        let q = eng::damage_question(self.state).expect("damage to be split");
        let mut slots: Vec<(Id, u32)> = q.slots.iter().map(|(t, n)| match t {
            Target::Object(id) => (self.id(*id), *n),
            Target::Player(_) => unreachable!("a player is no slot of its own (`DamageQuestion::through`)"),
        }).collect();
        slots.sort_unstable_by_key(|s| s.0);
        Split { source: self.id(q.source), power: q.power, slots }
    }

    /// `objs` and `order` as in the view.
    fn declare(&self, objs: &[Obj], order: &[Vec<u16>; 2]) -> Declare {
        let (state, me) = (self.state, usize::from(self.me.0));
        // The creatures with the engine's objects, in the order of the view.
        let mut of: SmallVec<[(Id, ObjId); 64]> = state.battlefield.iter().map(|&id| (self.id(id), id)).collect();
        of.sort_unstable_by_key(|x| x.0);
        let side = |s: usize| -> SmallVec<[(&Obj, ObjId); 32]> {
            // Phased-out creatures are none of these.
            order[s].iter().map(|&i| &objs[usize::from(i)]).filter_map(|o| of.binary_search_by_key(&o.id, |x| x.0).ok().map(|k| (o, of[k].1))).collect()
        };
        let (mine, theirs) = (side(me), side(1 - me));
        let blocking = matches!(state.flow, Flow::DeclareBlockers { .. });
        let mut asks = Vec::new();
        let mut stops_mine = vec![0u128; order[me].len()];
        let mut stops_theirs = vec![0u128; order[1 - me].len()];
        let place = |s: usize, id: Id| order[s].iter().position(|&i| objs[usize::from(i)].id == id).expect("a creature of the side");
        let mut needs = Vec::new();
        if blocking {
            let attackers: SmallVec<[(&Obj, ObjId); 32]> = theirs.iter().copied().filter(|(_, a)| state.combat.as_ref().is_some_and(|c| c.attacker(*a).is_some())).collect();
            for &(o, id) in mine.iter().filter(|(_, id)| eng::can_block(state, *id)) {
                let to: Vec<Option<Id>> = attackers.iter().filter(|(_, a)| eng::can_block_pair(state, id, *a)).map(|(a, _)| Some(a.id)).collect();
                if !to.is_empty() {
                    let k = place(me, o.id);
                    if k < 128 {
                        to.iter().flatten().for_each(|a| stops_theirs[place(1 - me, *a)] |= 1 << k);
                    }
                    asks.push((o.id, to));
                }
            }
            needs.extend(attackers.iter().map(|(o, a)| (o.id, eng::min_blockers(state, *a) as u32)).filter(|n| n.1 > 1));
        } else {
            for &(o, id) in mine.iter().filter(|(_, id)| eng::can_attack(state, *id)) {
                let mut to: Vec<Option<Id>> = eng::attack_targets(state, id).into_iter().map(|t| if let Target::Object(at) = t { Some(self.id(at)) } else { None }).collect();
                to.sort_unstable();
                if !to.is_empty() {
                    asks.push((o.id, to));
                }
            }
            for (attackers, blockers, s, out) in [(&mine, &theirs, me, &mut stops_mine), (&theirs, &mine, 1 - me, &mut stops_theirs)] {
                for (a, attacker) in attackers {
                    let mask = &mut out[place(s, a.id)];
                    for (b, blocker) in blockers {
                        let k = place(1 - s, b.id);
                        if k < 128 && eng::can_block_pair(state, *blocker, *attacker) {
                            *mask |= 1 << k;
                        }
                    }
                }
            }
            needs.extend(mine.iter().chain(&theirs).filter(|(o, _)| o.keys.has(Keys::MENACE)).map(|(o, _)| (o.id, 2)));
        }
        needs.sort_unstable();
        Declare { blocking, asks, stops_mine, stops_theirs, needs }
    }
}

/// A deck list as a view holds it: each name once, with its count, by text.
pub fn deck(names: &[String]) -> Arc<Vec<(Name, u32)>> {
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    let mut out: Vec<(Name, u32)> = Vec::new();
    for n in sorted {
        match out.last_mut() {
            Some((x, k)) if x.text == n => *k += 1,
            _ => out.push((crate::names::name(n), 1)),
        }
    }
    Arc::new(out)
}
