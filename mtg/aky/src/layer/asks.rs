//! phase's name for each of the engine's questions, and its action for each option
//! (engine-decisions.md 10, inputs.md 3.2, 6.4 and 8).

use std::sync::OnceLock;

use antikythera_core::card::{AbilityDef, AbilityId, CardPool, CardRef, Effect, Subtype};
use antikythera_core::decision::{Choice, Decision, DecisionKind};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::mana::Color;
use antikythera_core::state::{Flow, GameState, ObjKind, Target, Zone};
use smallvec::SmallVec;

use super::{land_face, Layer, Move, Opt};
use crate::act::{Act, Other, Tgt, Val};
use crate::cards::{ability_index, cards};
use crate::differences::MOST_X;
use crate::eng;
use crate::names::text;
use crate::steps;
use crate::view::{Id, Split};
use crate::waiting::Waiting;

/// The number of a card an option names.
pub(super) fn id(layer: &Layer, object: ObjId) -> Id {
    let state = eng::shown(&layer.engine);
    layer.id(state, object).unwrap_or_else(|| {
        let d = layer.engine.current().decision();
        panic!("an option names {object:?} ({}), no card of the state: {:?} {:?}", state.name_of_or_lki(object), d.map(|d| d.kind), d.map(|d| &d.options))
    })
}

fn tgt(layer: &Layer, t: Target) -> Tgt {
    match t {
        Target::Object(o) => Tgt::Card(id(layer, o)),
        Target::Player(p) => Tgt::Player(p.0),
    }
}

/// The entry for `Counts::unknown`: "Kind / card", and what is wrong if that isn't clear.
pub(super) fn unknown(layer: &Layer, d: &Decision, what: &str) -> String {
    let kind = format!("{:?}", d.kind);
    let kind = kind.split([' ', '{']).next().expect("a name");
    let card = asking(layer, d).map_or("no card", |c| cards().pool.get(c).name.as_str());
    format!("{kind} / {card}{what}")
}

/// A target of a triggered ability is TriggerTargetSelection, one of a spell or an
/// activated ability TargetSelection.
pub(super) fn is_trigger(state: &GameState, spell: ObjId) -> bool {
    state.objects.get(spell).and_then(|o| o.ability).is_some_and(|a| !matches!(state.pool.ability(a.ability), AbilityDef::Activated(_)))
}

fn def_of(state: &GameState, id: ObjId) -> Option<CardRef> {
    state.objects.get(id).map(|o| o.def).or_else(|| state.lki.get(&id).map(|l| l.object.def))
}

/// The card that asks: the source of what resolves, or of what is being paid for.
fn asking(layer: &Layer, d: &Decision) -> Option<CardRef> {
    let state = eng::shown(&layer.engine);
    let of = |id: ObjId| match state.objects.get(id).and_then(|o| o.ability) {
        Some(a) => def_of(state, a.source),
        None => def_of(state, id),
    };
    match d.kind {
        DecisionKind::YouMay { def } | DecisionKind::PayOrCounter { def } | DecisionKind::TopOrBottom { def } | DecisionKind::ChooseOption { def } => Some(def),
        DecisionKind::ChooseTarget { spell, .. } | DecisionKind::ChooseMode { spell } | DecisionKind::ChooseX { spell } | DecisionKind::ChooseSacrifice { spell }
        | DecisionKind::ChooseDiscardCost { spell } | DecisionKind::ChooseAdditionalCost { spell } | DecisionKind::Kicker { spell } | DecisionKind::Divide { spell } => of(spell),
        // (Of a spell cast for free in the middle of an effect only the stack tells.)
        _ => eng::resolving(&layer.engine).and_then(of).or_else(|| layer.memory.doing.and_then(|x| def_of(layer.engine.state(), x.0))).or_else(|| state.stack.last().and_then(|x| of(*x))),
    }
}

/// Which kinds of effects are in what asks, read off the text the engine writes of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Says {
    /// "Unless": what is paid for not to suffer an effect.
    unless: bool,
    dig: bool,
    search: bool,
    /// Scry or surveil.
    arranges: bool,
    /// Something enters, or a copy is made.
    brings: bool,
    /// Manifest dread: one of the two top cards enters face down.
    dread: bool,
}

impl Says {
    fn of(a: &AbilityDef) -> Says {
        let text = format!("{a:?}");
        let any = |l: &[&str]| l.iter().any(|x| text.contains(x));
        Says {
            unless: any(&["UnlessPays", "UnlessSacrifices"]),
            dig: any(&["Dig {"]),
            search: any(&["Search"]),
            arranges: any(&["Scry", "Surveil"]),
            brings: any(&["Battlefield", "CreateTokenCopy", "Dig {", "PutFromHand"]),
            dread: any(&["ManifestDread"]),
        }
    }

    fn and(self, o: Says) -> Says {
        Says { unless: self.unless || o.unless, dig: self.dig || o.dig, search: self.search || o.search, arranges: self.arranges || o.arranges, brings: self.brings || o.brings, dread: self.dread || o.dread }
    }
}

/// [`Says`] of the pool's abilities, by `AbilityId`: each is written out once.
fn says(pool: &CardPool, a: AbilityId) -> Says {
    static SAID: OnceLock<Vec<OnceLock<Says>>> = OnceLock::new();
    let said = SAID.get_or_init(|| cards().abilities.iter().map(|_| OnceLock::new()).collect());
    *said[a.0 as usize].get_or_init(|| Says::of(pool.ability(a)))
}

/// What the effect that asks says; nothing if none is resolving.
fn effects(layer: &Layer) -> Says {
    let state = eng::shown(&layer.engine);
    let Some(o) = eng::resolving(&layer.engine).and_then(|id| state.objects.get(id)) else { return Says::default() };
    match o.ability {
        Some(a) => says(&state.pool, a.ability),
        None => {
            let spell = |a: &&AbilityId| matches!(state.pool.ability(**a), AbilityDef::Spell { .. } | AbilityDef::Modal(_));
            state.pool.get(o.def).ability_ids.iter().filter(spell).map(|a| says(&state.pool, *a)).fold(Says::default(), Says::and)
        }
    }
}

/// `ChooseCard` and `ChooseOption` by the card, where the kind doesn't say what
/// phase calls it (engine-decisions.md 10.3).
const BY_CARD: &[(&str, bool, Waiting)] = &[
    // (card, whether `ChooseOption`, name)
    ("Strongbox Raider", false, Waiting::ChooseFromZoneChoice),
    ("Chandra, Flameshaper", false, Waiting::ChooseFromZoneChoice),
    ("Inspiration from Beyond", false, Waiting::EffectZoneChoice),
    ("Vampire Gourmand", false, Waiting::EffectZoneChoice),
    ("High-Society Hunter", false, Waiting::EffectZoneChoice),
    ("Liliana, Dreadhorde General", false, Waiting::CategoryChoice),
    ("Curator of Destinies", false, Waiting::SeparatePilesPartition),
    ("Curator of Destinies", true, Waiting::SeparatePilesChoice),
    ("Etali, Primal Storm", false, Waiting::CastOffer),
    ("Quilled Greatwurm", false, Waiting::RemoveCountersChoice),
    ("Muldrotha, the Gravetide", true, Waiting::ChoosePermanentTypeSlot),
    // DSK, by phase's card data and what its effects ask.
    ("Abhorrent Oculus", false, Waiting::PayCost),
    ("Collected Company", false, Waiting::DigBottomOrder),
    ("Disturbing Mirth", false, Waiting::EffectZoneChoice),
    ("Fear of Exposure", false, Waiting::PayCost),
    ("Ghostly Dancers", false, Waiting::EffectZoneChoice),
    ("Ghostly Dancers", true, Waiting::ChooseOneOfBranch),
    ("Greenhouse // Rickety Gazebo", false, Waiting::EffectZoneChoice),
    ("Rickety Gazebo", false, Waiting::EffectZoneChoice),
    ("Kona, Rescue Beastie", false, Waiting::EffectZoneChoice),
    ("Miasma Demon", false, Waiting::DiscardChoice),
    ("Monstrous Emergence", false, Waiting::PayCost),
    ("Nashi, Searcher in the Dark", false, Waiting::EffectZoneChoice),
    ("Orphans of the Wheat", false, Waiting::EffectZoneChoice),
    ("Overlord of the Balemurk", false, Waiting::EffectZoneChoice),
    ("Saw", false, Waiting::EffectZoneChoice),
    ("Say Its Name", false, Waiting::EffectZoneChoice),
    ("Trial of Agony", false, Waiting::ChooseFromZoneChoice),
    ("Under the Skin", false, Waiting::EffectZoneChoice),
    ("Victor, Valgavoth's Seneschal", false, Waiting::EffectZoneChoice),
    ("Anthropede", true, Waiting::ChooseOneOfBranch),
    ("Osseous Sticktwister", true, Waiting::ChooseOneOfBranch),
    ("Reluctant Role Model", true, Waiting::ChooseOneOfBranch),
];

/// The cards the table names, for the test that they exist.
pub fn cards_named() -> impl Iterator<Item = &'static str> {
    BY_CARD.iter().map(|x| x.0)
}

fn by_card(layer: &Layer, d: &Decision, option: bool) -> Option<Waiting> {
    let name = &cards().pool.get(asking(layer, d)?).name;
    BY_CARD.iter().find(|x| x.1 == option && x.0 == name).map(|x| x.2)
}

/// Crew, saddle or station: an ability paid by tapping creatures.
enum Crews {
    Crew,
    Saddle,
    Station,
}

fn crews(a: &AbilityDef) -> Option<Crews> {
    let AbilityDef::Activated(a) = a else { return None };
    if a.cost.crew > 0 {
        return Some(if a.saddles() { Crews::Saddle } else { Crews::Crew });
    }
    a.text.to_ascii_lowercase().starts_with("station").then_some(Crews::Station)
}

/// The vehicle, mount or spacecraft whose cost is being paid.
fn crewing(layer: &Layer) -> Option<(ObjId, Crews)> {
    let (source, ability) = layer.memory.doing?;
    crews(layer.engine.state().pool.ability(ability?)).map(|c| (source, c))
}

/// Whether the ability whose cost is being paid takes several permanents ("tap ten
/// untapped Elves you control", Lathril): the first is named in the engine's `Activate`,
/// each of the others is asked for.
fn pays_several(layer: &Layer) -> bool {
    let cost = |a| if let AbilityDef::Activated(a) = layer.engine.state().pool.ability(a) { a.cost.count > 1 && a.cost.sacrifice.is_some() } else { false };
    layer.memory.doing.and_then(|d| d.1).is_some_and(cost)
}

/// phase's name for the engine's question. `Err`: the nearest name; the caller counts it.
pub fn waiting(layer: &Layer, d: &Decision) -> Result<Waiting, Waiting> {
    use DecisionKind as K;
    let state = layer.engine.state();
    Ok(match d.kind {
        K::PriorityAction => Waiting::Priority,
        // The bottom is part of the mulligan on phase.
        K::Mulligan | K::Bottom => {
            if d.options.contains(&Choice::Accept) {
                return Err(Waiting::MulliganDecision);
            }
            Waiting::MulliganDecision
        }
        K::ChooseTarget { spell, .. } => if is_trigger(eng::shown(&layer.engine), spell) { Waiting::TriggerTargetSelection } else { Waiting::TargetSelection },
        K::DeclareAttackers | K::ChooseAttackTarget { .. } => Waiting::DeclareAttackers,
        K::DeclareBlockers => Waiting::DeclareBlockers,
        K::AssignCombatDamage { attacker } => if attacks(state, attacker) { Waiting::AssignCombatDamage } else { Waiting::AssignBlockerDamage },
        K::Discard => {
            if matches!(state.flow, Flow::Discarding) && !layer.engine.mid_decision() {
                Waiting::DiscardToHandSize
            } else if d.options.iter().any(|c| matches!(c, Choice::Discard { card, .. } if eng::shown(&layer.engine).objects.get(*card).is_some_and(|o| o.owner != whose(layer, d)))) {
                // A card picked from the other's hand.
                Waiting::RevealChoice
            } else if effects(layer).unless {
                Waiting::WardDiscardChoice
            } else {
                Waiting::DiscardChoice
            }
        }
        K::OrderTriggers => Waiting::OrderTriggers,
        K::ChooseReplacement => Waiting::ReplacementChoice,
        K::LegendRule => Waiting::ChooseLegend,
        K::ChooseMode { spell } => if eng::shown(&layer.engine).objects.get(spell).is_some_and(|o| o.ability.is_some()) { Waiting::AbilityModeChoice } else { Waiting::ModeChoice },
        K::YouMay { .. } => Waiting::OptionalEffectChoice,
        K::ChooseCopy => Waiting::CopyTargetChoice,
        K::ChooseX { .. } | K::Multikicker { .. } | K::Replicate { .. } => Waiting::ChooseXValue,
        K::ChooseSacrifice { .. } | K::ChooseDiscardCost { .. } | K::Bargain { .. } | K::Casualty { .. } => Waiting::PayCost,
        K::Scry { .. } => Waiting::ScryChoice,
        K::Surveil { .. } => Waiting::SurveilChoice,
        K::ChooseColor => if resolves_to_mana(layer) { Waiting::ChooseManaColor } else { Waiting::NamedChoice },
        K::ChooseType => Waiting::NamedChoice,
        K::Edict => if effects(layer).unless { Waiting::WardSacrificeChoice } else { Waiting::EffectZoneChoice },
        K::SearchLibrary => {
            let e = effects(layer);
            match (e.dig, e.search) {
                (true, false) => Waiting::DigChoice,
                (false, true) => Waiting::SearchChoice,
                _ => return Err(Waiting::SearchChoice),
            }
        }
        // "Your choice of": as `ChooseOption`.
        K::PayOrCounter { .. } => if d.options.iter().any(|c| matches!(c, Choice::Mode(_))) { Waiting::UnlessPaymentChooseCost } else { Waiting::UnlessPayment },
        K::TopOrBottom { .. } => Waiting::TopOrBottomChoice,
        K::ChooseAdditionalCost { .. } | K::Kicker { .. } | K::Buyback { .. } | K::Offspring { .. } | K::Teamwork { .. } | K::Gift { .. } | K::OptionalCost { .. } => Waiting::OptionalCostChoice,
        K::Conspire { .. } => if d.options.contains(&Choice::Accept) { Waiting::OptionalCostChoice } else { Waiting::PayCost },
        K::PutFromHand => Waiting::EffectZoneChoice,
        K::RevealHandOrTop => Waiting::RevealChoice,
        K::CastFromExile { .. } => Waiting::CastOffer,
        K::Divide { .. } => Waiting::DistributeAmong,
        K::Splice { .. } => Waiting::SpliceOffer,
        K::CopyTarget { .. } => Waiting::CopyRetarget,
        K::PhyrexianLife { .. } => Waiting::PhyrexianPayment,
        K::FormBand { .. } => return Err(Waiting::ChooseObjectsSelection),
        K::ChooseCard if d.options.iter().any(|c| matches!(c, Choice::Discard { card, .. } if *card == ObjId::default())) => Waiting::NamedChoice,
        K::ChooseCard => {
            if !layer.engine.mid_decision() {
                // Cards exiled from the hand as a cost.
                return Ok(Waiting::PayCost);
            }
            if eng::resolving(&layer.engine).is_none() {
                match crewing(layer).map(|c| c.1) {
                    Some(Crews::Crew) => return Ok(Waiting::CrewVehicle),
                    Some(Crews::Saddle) => return Ok(Waiting::SaddleMount),
                    Some(Crews::Station) | None => {}
                }
                if pays_several(layer) {
                    return Ok(Waiting::PayCost);
                }
            }
            if effects(layer).dread && in_library(layer, d) {
                return Ok(Waiting::ManifestDreadChoice);
            }
            match by_card(layer, d, false) {
                _ if hosts(layer, d) => Waiting::ReturnAsAuraTarget,
                _ if arranges(layer, d) => Waiting::LibraryTopArrangement,
                Some(w) => w,
                None => return Err(Waiting::EffectZoneChoice),
            }
        }
        K::ChooseOption { .. } => {
            if d.options.iter().all(|c| matches!(c, Choice::Unlock { .. })) {
                Waiting::ChooseRoomDoor
            } else if let Some(w) = by_card(layer, d, true) {
                w
            } else if effects(layer).unless {
                Waiting::UnlessPaymentChooseCost
            } else if labels(d, "cast ") {
                Waiting::ModalFaceChoice
            } else if labels(d, "flashback ") {
                // Its own flashback cost or the one given to it (Think Twice beside Sphinx
                // of Forgotten Lore).
                Waiting::CastingVariantChoice
            } else if granted(layer, d) {
                // Which permanent's alternative cost (Leyline of Mutation beside Warped Space).
                Waiting::CastingVariantChoice
            } else if labels(d, "remove a ") {
                // Which kind of counter pays (Quilled Greatwurm).
                Waiting::RemoveCountersChoice
            } else {
                return Err(Waiting::ChooseOneOfBranch);
            }
        }
    })
}

/// Whether every option is labelled so.
fn labels(d: &Decision, start: &str) -> bool {
    !d.labels.is_empty() && d.labels.iter().all(|l| l.starts_with(start))
}

/// Whether each option is a cost some permanent gives a spell, labelled with its name:
/// "Warped Space, {0}".
fn granted(layer: &Layer, d: &Decision) -> bool {
    let state = eng::shown(&layer.engine);
    let named = |l: &String| state.battlefield.iter().any(|id| l.strip_prefix(state.name_of(*id)).is_some_and(|rest| rest.is_empty() || rest.starts_with(", ")));
    !d.labels.is_empty() && d.labels.iter().all(named)
}

/// Whose question it is, when another decides for them.
fn whose(layer: &Layer, d: &Decision) -> PlayerId {
    layer.engine.controlled_player().unwrap_or(d.player)
}

fn attacks(state: &GameState, id: ObjId) -> bool {
    state.combat.as_ref().is_some_and(|c| c.attacker(id).is_some())
}

/// The order of the cards that stay on top after scry or surveil.
fn arranges(layer: &Layer, d: &Decision) -> bool {
    effects(layer).arranges && in_library(layer, d)
}

/// Whether every option is a card of the library of whoever chooses.
fn in_library(layer: &Layer, d: &Decision) -> bool {
    let state = eng::shown(&layer.engine);
    d.options.iter().all(|c| matches!(c, Choice::Target(Target::Object(id)) if state.objects.get(*id).is_some_and(|o| o.zone == Zone::Library && o.owner == whose(layer, d))))
}

/// What an Aura enters attached to that isn't cast: permanents to choose from while an
/// effect brings something into play or makes a copy (what such effects choose to
/// bring lies elsewhere), or while an Aura comes back from exile ([`comes_back`]).
fn hosts(layer: &Layer, d: &Decision) -> bool {
    let state = eng::shown(&layer.engine);
    d.options.iter().all(|c| matches!(c, Choice::Target(Target::Object(id)) if state.objects.get(*id).is_some_and(|o| o.zone == Zone::Battlefield)))
        && (comes_back(layer, d) || effects(layer).brings)
}

/// Whether an Aura exiled "until this leaves" is on its way back, whatever made the
/// other leave: in the middle of this action the link between the two has gone, the card
/// lies in exile still, and the options are just what it can be attached to.
fn comes_back(layer: &Layer, d: &Decision) -> bool {
    let (before, now) = (layer.engine.state(), eng::shown(&layer.engine));
    before.linked_exiles.iter().filter(|l| l.until && !l.to_hand && !now.linked_exiles.iter().any(|n| (n.source, n.card) == (l.source, l.card))).any(|l| {
        let aura = now.objects.get(l.card).filter(|o| o.zone == Zone::Exile);
        // It comes back under its owner's control.
        aura.and_then(|o| Some((now.pool.get(o.def).enchant()?, o.owner))).is_some_and(|(spec, owner)| {
            let legal = |h: &&ObjId| now.is_legal_attachment(spec, **h, owner);
            now.battlefield.iter().filter(legal).count() == d.options.len() && d.options.iter().all(|c| matches!(c, Choice::Target(Target::Object(id)) if legal(&id)))
        })
    })
}

/// The colour asked for is one of mana.
fn resolves_to_mana(layer: &Layer) -> bool {
    let state = eng::shown(&layer.engine);
    let Some(o) = eng::resolving(&layer.engine).and_then(|id| state.objects.get(id)) else {
        return layer.memory.doing.and_then(|d| d.1).is_some_and(|a| state.pool.ability(a).effects().iter().any(Effect::adds_mana));
    };
    match o.ability {
        Some(a) => state.pool.ability(a.ability).effects().iter().any(Effect::adds_mana),
        None => state.pool.get(o.def).abilities.iter().filter(|a| matches!(a, AbilityDef::Spell { .. })).any(|a| a.effects().iter().any(Effect::adds_mana)),
    }
}

/// phase's name for the choice of what pays for an ability. A station taps a creature,
/// which the engine offers like a sacrifice; crew and saddle it asks for themselves.
pub(super) fn payment(state: &GameState, c: &Choice) -> Waiting {
    let Choice::Activate { ability, .. } = c else { unreachable!("{c:?} is no payment") };
    if let Some(Crews::Station) = crews(state.pool.ability(*ability)) { Waiting::StationTarget } else { Waiting::PayCost }
}

/// The card that pays, at a question of that name.
pub(super) fn paid_with(layer: &Layer, c: &Choice, discard: bool, w: Waiting) -> Act {
    let Choice::Activate { source, sacrifice, discard: thrown, .. } = c else { unreachable!("{c:?} is no payment") };
    let with = if discard { *thrown } else { *sacrifice }.map(|o| id(layer, o));
    match w {
        Waiting::StationTarget => Act::Station { of: id(layer, *source), with },
        _ => Act::Select(with.into_iter().collect()),
    }
}

/// phase's action for one of the engine's options at a question named `w`.
pub fn act(layer: &Layer, d: &Decision, choice: &Choice, w: Waiting) -> Act {
    let card = |o: &ObjId| id(layer, *o);
    // One card picked, or none.
    let pick = |o: Option<ObjId>| {
        let c = o.map(|o| id(layer, o));
        match w {
            Waiting::CastOffer => Act::FreeCast(c),
            Waiting::CrewVehicle | Waiting::SaddleMount if c.is_some() => {
                let of = id(layer, layer.memory.doing.expect("an ability is being paid for").0);
                match w {
                    Waiting::CrewVehicle => Act::Crew { of, with: c },
                    _ => Act::Saddle { of, with: c },
                }
            }
            Waiting::TargetSelection | Waiting::TriggerTargetSelection | Waiting::CopyTargetChoice | Waiting::CopyRetarget | Waiting::ReturnAsAuraTarget => Act::Target(c.map(Tgt::Card)),
            _ => Act::Select(c.into_iter().collect()),
        }
    };
    let other = |kind: &str, cards: Vec<Id>, values: Vec<Val>| Act::Other(Box::new(Other { kind: text(kind), cards, values, mana: false }));
    let number = |n: usize| u32::try_from(n).expect("a small number");
    match choice {
        Choice::Keep => Act::Mulligan { again: false },
        Choice::Mulligan => Act::Mulligan { again: true },
        Choice::Bottom(o) => pick(Some(*o)),
        Choice::Pass => Act::Pass,
        Choice::PlayLand(o) => Act::PlayLand(card(o)),
        Choice::CastFace { card: o, .. } if land_face(layer.engine.state(), choice) => Act::PlayLand(card(o)),
        c if super::cast_of(c).is_some() => Act::Cast(card(&super::cast_of(c).expect("just seen"))),
        Choice::Target(Target::Object(o)) if d.kind == DecisionKind::SearchLibrary && w == Waiting::SearchChoice => Act::Select(vec![lowest_copy(layer, whose(layer, d), *o)]),
        // To keep a copied spell's target that is no more, a token that has died: there is
        // nothing to name, and phase says None whenever a target is kept.
        Choice::Target(Target::Object(o)) if w == Waiting::CopyRetarget && layer.object(eng::shown(&layer.engine), card(o)).is_none() => pick(None),
        // "Choose a card name": no card, but its name.
        Choice::Discard { card, def } if *card == ObjId::default() => Act::Named(text(&layer.engine.state().pool.get(*def).name)),
        Choice::Target(Target::Object(o)) | Choice::CopyOf { obj: o, .. } | Choice::Sacrifice(o) | Choice::Discard { card: o, .. } => pick(Some(*o)),
        Choice::Target(t) | Choice::AttackTarget(t) => Act::Target(Some(tgt(layer, *t))),
        Choice::Done | Choice::NoCopy => pick(None),
        // Who attacks together with a creature with banding (CR 702.22c).
        Choice::AddAttacker(o) => pick(Some(*o)),
        Choice::Trigger(_) => {
            let i = d.options.iter().position(|c| c == choice).expect("one of the options");
            let mut order = layer.memory.order.clone();
            order.push(layer.unordered(i).expect("as many places as triggers"));
            if order.len() as u32 + 1 == layer.memory.triggers {
                // The one that is left: what is missing of 0 + 1 + ... + n.
                order.push((0..layer.memory.triggers).sum::<u32>() - order.iter().sum::<u32>());
            }
            Act::OrderTriggers(order)
        }
        Choice::Replacement { index, .. } => Act::Replacement(number(*index)),
        Choice::Activate { source, ability, .. } => {
            let (state, of) = (layer.engine.state(), card(source));
            // A second ability to crew (a Vehicle that has another's too) goes by its place.
            let crew = |a: &AbilityId| crews(state.pool.ability(*a));
            let first = || state.characteristics(*source).is_none_or(|c| c.abilities.iter().find(|a| crew(a).is_some()) == Some(ability));
            match crew(ability).filter(|_| first()) {
                Some(Crews::Crew) => Act::Crew { of, with: None },
                Some(Crews::Saddle) => Act::Saddle { of, with: None },
                Some(Crews::Station) => Act::Station { of, with: None },
                None => {
                    let c = state.characteristics(*source).expect("the source of an ability");
                    let mut has: SmallVec<[AbilityId; 8]> = c.abilities.iter().copied().collect();
                    // Given to a card in a hand or graveyard (Tectonic Reformation: cycling),
                    // which its own characteristics don't tell: after those it has.
                    if !has.contains(ability) {
                        let given = d.options.iter().filter_map(|c| if let Choice::Activate { source: s, ability, .. } = c { (s == source).then_some(*ability) } else { None });
                        for a in given {
                            if !has.contains(&a) {
                                has.push(a);
                            }
                        }
                    }
                    Act::Activate { source: of, index: ability_index(&has, *ability) }
                }
            }
        }
        Choice::KeepLegend { obj, .. } => Act::Legend(card(obj)),
        Choice::Mode(i) => match (d.kind, w) {
            (DecisionKind::ChooseMode { spell }, _) => Act::Modes(printed_modes(eng::shown(&layer.engine), spell, *i)),
            (DecisionKind::ChooseAdditionalCost { .. }, _) => Act::OptionalCost(number(*i)),
            // `Effect::UnlessSacrifices`: 0 sacrifices, 1 discards, 3 pays life, 2 does none.
            (DecisionKind::ChooseOption { .. }, Waiting::UnlessPaymentChooseCost) if d.labels.is_empty() => Act::UnlessBranch(match i {
                2 => None,
                3 => Some(2),
                i => Some(number(*i)),
            }),
            (_, Waiting::UnlessPaymentChooseCost) => Act::UnlessBranch(Some(number(*i))),
            (_, Waiting::SeparatePilesChoice) => other("ChoosePile", Vec::new(), vec![Val::Text(text("pile"), text(if *i == 0 { "A" } else { "B" }))]),
            (_, Waiting::ChoosePermanentTypeSlot) => {
                // "cast it as the artifact"
                let slot = d.labels.get(*i).and_then(|l| l.rsplit(' ').next()).unwrap_or("");
                let slot = slot.chars().take(1).flat_map(char::to_uppercase).chain(slot.chars().skip(1)).collect::<String>();
                other("ChoosePermanentTypeSlot", Vec::new(), vec![Val::Text(text("slot"), text(&slot))])
            }
            (_, Waiting::ModalFaceChoice) => Act::ModalFace(*i > 0),
            (_, Waiting::CastingVariantChoice) => Act::CastVariant(number(*i)),
            _ => Act::Branch(number(*i)),
        },
        Choice::Accept | Choice::Decline => {
            let yes = *choice == Choice::Accept;
            match (d.kind, w) {
                (DecisionKind::CastFromExile { card: o }, _) => pick(yes.then_some(o)),
                (_, Waiting::OptionalCostChoice) => Act::OptionalCost(u32::from(!yes)),
                (_, Waiting::UnlessPayment) => Act::PayUnless(yes),
                (_, Waiting::UnlessPaymentChooseCost) if !yes => Act::UnlessBranch(None),
                (_, Waiting::TopOrBottomChoice) => Act::TopOrBottom(yes),
                (_, Waiting::OptionalEffectChoice) => Act::Optional(yes),
                _ if !yes => pick(None),
                _ => other("accept", Vec::new(), Vec::new()),
            }
        }
        Choice::X(n) => Act::X(*n),
        Choice::ScryBottom(leave) | Choice::SurveilGraveyard(leave) => {
            // One option names all the cards looked at.
            let all = d.options.iter().filter_map(|c| if let Choice::ScryBottom(l) | Choice::SurveilGraveyard(l) = c { Some(l) } else { None }).max_by_key(|l| l.len()).expect("this one at least");
            let library = &eng::shown(&layer.engine).players[usize::from(whose(layer, d).0)].library;
            Act::Select(library.iter().rev().filter(|o| all.contains(o) && !leave.contains(o)).map(card).collect())
        }
        Choice::Color(c) if w == Waiting::ChooseManaColor => Act::ManaColor(Color::ALL.iter().position(|x| x == c).expect("five colours") as u8),
        Choice::Color(c) => Act::Named(text(match c {
            Color::White => "White",
            Color::Blue => "Blue",
            Color::Black => "Black",
            Color::Red => "Red",
            Color::Green => "Green",
        })),
        Choice::Subtype(s) => Act::Named(text(layer.engine.state().pool.subtype_name(*s))),
        // phase activates these from the hand, too (floor.md 8.1).
        Choice::Suspend(o) | Choice::Plot(o) => Act::Activate { source: card(o), index: 0 },
        Choice::Foretell(o) => Act::Foretell(card(o)),
        Choice::CastFaceDown(o) => Act::FaceDown(card(o)),
        Choice::TurnFaceUp(o) => Act::TurnFaceUp(card(o)),
        Choice::Unlock { obj, door } => Act::Unlock { room: card(obj), right: *door == 1 },
        Choice::IgnoreSearchBan(o) => other("ignore_search_ban", vec![card(o)], Vec::new()),
        Choice::Divide(parts) => {
            let DecisionKind::Divide { spell } = d.kind else { unreachable!("only asked at `Divide`") };
            // The targets it is divided among are the last ones.
            let targets = &layer.engine.state().objects[spell].targets;
            Act::Distribute(targets[targets.len() - parts.len()..].iter().zip(parts).map(|(t, n)| (tgt(layer, *t), *n)).collect())
        }
        c => unreachable!("{c:?} at {:?}: declared whole, or listed above", d.kind),
    }
}

/// The cards of a search, each once: the engine merges the copies in the library, but not
/// those already found, when it asks which of them goes where. Of the cards on top (a dig)
/// each one is asked for.
pub(super) fn found(layer: &Layer, d: &Decision) -> Vec<Move> {
    let all = 0..d.options.len() as u32;
    if waiting(layer, d) != Ok(Waiting::SearchChoice) {
        return all.map(Move::Engine).collect();
    }
    let state = layer.engine.state();
    let mut seen: SmallVec<[CardRef; 32]> = SmallVec::new();
    let new = |k: &u32| {
        let Choice::Target(Target::Object(o)) = d.options[*k as usize] else { return true };
        let Some(o) = state.objects.get(o).filter(|o| o.zone == Zone::Library) else { return true };
        let new = !seen.contains(&o.def);
        seen.push(o.def);
        new
    };
    all.filter(new).map(Move::Engine).collect()
}

/// The engine names the first copy from the top, which says where it lies. This is the
/// number of the copy with the lowest one, among the cards searched.
fn lowest_copy(layer: &Layer, searcher: PlayerId, found: ObjId) -> Id {
    let state = eng::shown(&layer.engine);
    let o = &state.objects[found];
    if o.zone != Zone::Library {
        return id(layer, found);
    }
    let library = &state.players[usize::from(o.owner.0)].library;
    let searched = library.iter().rev().take(state.search_limit(searcher));
    searched.filter(|c| state.objects[**c].def == o.def).map(|c| id(layer, *c)).min().unwrap_or_else(|| id(layer, found))
}

/// The modes of the card an option stands for, counted as printed. "Choose two" is one
/// mode of the engine's for each two, whose text is that of its parts.
fn printed_modes(state: &GameState, spell: ObjId, i: usize) -> Vec<u32> {
    let modes = state.modes_of(spell).expect("modes to choose from");
    fn parts(text: &str) -> impl Iterator<Item = &str> {
        text.split(" + ").filter(|t| *t != "no mode")
    }
    // The sets are listed in the printed order of their modes, so a mode that is new comes
    // after all that were seen before it.
    let mut printed: Vec<&str> = Vec::new();
    for p in modes.iter().flat_map(|m| parts(&m.text)) {
        if !printed.contains(&p) {
            printed.push(p);
        }
    }
    parts(&modes[i].text).map(|p| printed.iter().position(|x| *x == p).expect("just listed") as u32).collect()
}

/// The ways to split combat damage (`steps::splits`), in the order they are made.
pub(super) fn splits(layer: &Layer) -> Vec<Opt> {
    let state = layer.engine.state();
    let q = eng::damage_question(state).expect("damage to be split");
    let number = |t: &Target| match t {
        Target::Object(o) => layer.id(state, *o).expect("a creature in combat"),
        Target::Player(_) => unreachable!("a player is no slot of its own (`DamageQuestion::through`)"),
    };
    let mut slots: Vec<(Id, Target, u32)> = q.slots.iter().map(|(t, n)| (number(t), *t, *n)).collect();
    slots.sort_unstable_by_key(|s| s.0);
    let split = Split { source: layer.id(state, q.source).expect("a creature in combat"), power: q.power, slots: slots.iter().map(|s| (s.0, s.2)).collect() };
    let target = |id: Id| slots.iter().find(|s| s.0 == id).expect("one of the slots").1;
    let some = |to: &[(Id, u32)]| to.iter().filter(|x| x.1 > 0).map(|(x, n)| (target(*x), *n)).collect::<Vec<_>>();
    let mv = |act: &Act| match act {
        Act::Damage { unblocked: true, .. } => vec![(q.as_unblocked.expect("asked for"), q.power)],
        Act::Damage { to, trample, .. } => {
            let mut out = some(to);
            if *trample > 0 {
                out.push((q.through.expect("asked for"), *trample));
            }
            out
        }
        Act::BlockerDamage(to) => some(to),
        a => unreachable!("{a:?} is no split"),
    };
    let acts = steps::splits(&split, !attacks(state, q.source), q.through.is_some(), q.as_unblocked.is_some());
    acts.into_iter().map(|act| Opt { mv: Move::Damage(mv(&act)), act }).collect()
}

/// The values of X offered: up to [`MOST_X`], as the design says.
pub(super) fn numbers(d: &Decision) -> Vec<Move> {
    (0u32..).zip(&d.options).filter(|(_, c)| !matches!(c, Choice::X(n) if *n > MOST_X)).map(|(k, _)| Move::Engine(k)).collect()
}

/// So many creature types have a place among the options.
const MOST_TYPES: usize = 63;

/// The creature types offered (`layer.rs`, "The options").
pub(super) fn types(layer: &Layer, d: &Decision) -> Vec<Move> {
    let of = |k: u32| if let Choice::Subtype(t) = &d.options[k as usize] { *t } else { unreachable!("{:?} is no type", d.options[k as usize]) };
    let all = 0..d.options.len() as u32;
    if d.options.len() <= MOST_TYPES {
        return all.map(Move::Engine).collect();
    }
    // Those of the player it is chosen for, with what this action has made so far.
    let (state, me) = (eng::shown(&layer.engine), whose(layer, d));
    let name = |k: &u32| state.pool.subtype_name(of(*k));
    let mut groups: [Vec<Subtype>; 3] = Default::default();
    for (_, o) in state.objects.iter() {
        if o.owner == me && o.kind == ObjKind::Card {
            groups[0].extend(state.pool.get(o.card).printed.iter().flat_map(|c| c.subtypes.iter().copied()));
        }
    }
    for id in &state.battlefield {
        let mine = state.objects[*id].controller == me;
        groups[if mine { 1 } else { 2 }].extend(state.characteristics(*id).iter().flat_map(|c| c.subtypes.iter().copied()));
    }
    let mut out: Vec<u32> = Vec::new();
    for g in &groups {
        let mut new: Vec<u32> = all.clone().filter(|k| g.contains(&of(*k)) && !out.contains(k)).collect();
        new.sort_by_key(name);
        out.extend(new);
    }
    out.truncate(MOST_TYPES);
    if out.is_empty() {
        out.extend(all.min_by_key(name));
    }
    out.sort_unstable();
    out.into_iter().map(Move::Engine).collect()
}
