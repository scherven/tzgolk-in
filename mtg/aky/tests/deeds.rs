//! Whether options say what they do, and whether none is missing. Whole games by chance,
//! and after every step the state before and the state after are held against the
//! option's `Act`; written by someone who hadn't written the layer, from the meaning of
//! the acts (`act.rs`) and the engine's state alone.
//!
//! At every question of a game:
//!
//! - *Complete*: every option of the engine's own list is behind exactly one way through
//!   the layer's questions (the payment and the way to cast, asked afterwards, are walked
//!   through), but for mana abilities, creature types beyond the list and X above 30.
//!   Attacks and blocks: every declaration of the engine's own full list can be put
//!   together from what the creatures are asked, and is handed in as it is; anything else
//!   put together is made legal.
//! - *Nothing is decided in silence*: what is answered without a question had one answer in
//!   the engine's list, or was priority after an attack nobody made or in turn 1's draw step.
//! - *True*: the card cast is on the stack, the target is the spell's, what is discarded
//!   leaves the hand, what is kept lies on top ([`says`]). What happens only once an effect
//!   is over is owed, and looked at then.
//! - *A world dealt* there asks the same with the same options.
//!
//! What a card does to all this by itself (a creature sacrificed that comes back in the same
//! breath) is in [`KNOWN`], by card and reason.
//!
//! GAMES, FROM: how many and from which seed. GAME: this one alone. DECKS: "human" (the
//! file of people's decks), "two" (two colours of the format), "any" (any 24 cards of it),
//! "pool" (any cards the engine has); without it, by the seed. BOARDS=1: from crowded
//! boards instead of from the first turn. The format is MTG_FORMAT's.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use antikythera_core::card::{AbilityDef, CardRef, CardType};
use antikythera_core::decision::{Choice, Decision, DecisionKind as K, StepResult};
use antikythera_core::engine::{GameConfig, PlayerSetup, Setup, SetupPermanent};
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{Chosen, GameObject, GameState, PendingTrigger, Target, Zone};
use antikythera_core::turn::Step;
use mtg_aky::act::{Act, Tgt};
use mtg_aky::cards::cards;
use mtg_aky::layer::{Layer, Move, Opt, Status};
use mtg_aky::view::Id;
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky};
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Words of a fault that is none: what it says, the card (or ""), and why.
const KNOWN: &[(&str, &str, &str)] = &[
    ("Select", "Monstrous Emergence", "the creature is chosen or shown, and stays as it is"),
    ("Target", "Monstrous Emergence", "the engine keeps the creature chosen among the targets, before the one it is asked for"),
    ("Select", "Trial of Agony", "of the two creatures one is dealt damage, the other can't block"),
];

/// Lists of modes in the order of the card, though a text that lists them in other words
/// can't show it (looked at one by one).
const MODES_READ: &[&str] = &["Borrowed Malevolence", "Call Damage Control", "Karai's Technique", "Kitsune Ace", "Thermal Flux", "Vincent's Limit Break", "Wild Shape"];

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn number(name: &str, or: u64) -> u64 {
    var(name).map_or(or, |n| n.parse().expect("a number"))
}

/// What was seen: faults by their words with the first game each, and counts.
#[derive(Default)]
struct Seen {
    faults: BTreeMap<String, (u32, String)>,
    counts: BTreeMap<String, u32>,
    unknown: BTreeMap<String, (u32, u64)>,
}

impl Seen {
    fn count(&mut self, what: &str) {
        match self.counts.get_mut(what) {
            Some(n) => *n += 1,
            None => drop(self.counts.insert(what.into(), 1)),
        }
    }

    fn fault(&mut self, what: String, wherever: String) {
        self.faults.entry(what).or_insert((0, wherever)).0 += 1;
    }

    fn and(mut self, o: Seen) -> Seen {
        for (k, (n, w)) in o.faults {
            self.faults.entry(k).or_insert((0, w)).0 += n;
        }
        for (k, n) in o.counts {
            *self.counts.entry(k).or_default() += n;
        }
        for (k, (n, w)) in o.unknown {
            self.unknown.entry(k).or_insert((0, w)).0 += n;
        }
        self
    }
}

fn decision(l: &Layer) -> &Decision {
    l.engine.current().decision().expect("a question")
}

fn kind(d: &Decision) -> String {
    let text = format!("{:?}", d.kind);
    text.split([' ', '{']).next().expect("a name").to_string()
}

fn at<'a>(l: &Layer, s: &'a GameState, id: Id) -> Option<&'a GameObject> {
    l.object(s, id).and_then(|o| s.objects.get(o))
}

fn zone(l: &Layer, s: &GameState, id: Id) -> Option<Zone> {
    at(l, s, id).map(|o| o.zone)
}

/// The card behind a question, for the words of a fault.
fn asked_by(l: &Layer) -> String {
    let s = eng::shown(&l.engine);
    let d = decision(l);
    let of = |id: ObjId| s.objects.get(id).map_or_else(|| s.name_of_or_lki(id).to_string(), |o| s.name_of_or_lki(o.ability.map_or(id, |a| a.source)).to_string());
    match d.kind {
        K::YouMay { def } | K::PayOrCounter { def } | K::TopOrBottom { def } | K::ChooseOption { def } => s.pool.get(def).name.clone(),
        K::ChooseTarget { spell, .. } | K::ChooseMode { spell } | K::ChooseX { spell } | K::ChooseSacrifice { spell } | K::ChooseDiscardCost { spell }
        | K::ChooseAdditionalCost { spell } | K::Kicker { spell } | K::Divide { spell } | K::OptionalCost { spell } | K::Offspring { spell } => of(spell),
        _ => match (eng::resolving(&l.engine), l.memory.doing) {
            (Some(r), _) => of(r),
            (None, Some((o, _))) => format!("(paying) {}", s.name_of_or_lki(o)),
            // A spell cast in the middle of an effect.
            _ => s.stack.last().filter(|_| l.engine.mid_decision()).map(|o| of(*o)).unwrap_or_default(),
        },
    }
}

/// A claim that can be looked at only once the effect or the cast is over.
struct Owed {
    words: String,
    wherever: String,
    /// Until nothing is in the middle of happening. Else until no cost is being paid.
    holds: Box<dyn Fn(&Layer) -> bool>,
}

/// No effect resolving, no cast or activation unfinished.
fn at_rest(l: &Layer) -> bool {
    match l.engine.current() {
        StepResult::Over(_) => true,
        StepResult::Decision(d) => {
            !l.engine.mid_decision()
                && l.memory.paying.is_none()
                && l.memory.casting.is_none()
                && matches!(d.kind, K::PriorityAction | K::DeclareAttackers | K::DeclareBlockers | K::OrderTriggers | K::Mulligan | K::AssignCombatDamage { .. } | K::Discard | K::LegendRule)
        }
    }
}

fn wealth(s: &GameState, p: PlayerId) -> [i64; 5] {
    let mine = |tapped: Option<bool>| s.battlefield.iter().filter(|o| s.objects[**o].controller == p && tapped.is_none_or(|t| s.objects[**o].tapped == t)).count() as i64;
    let pl = &s.players[usize::from(p.0)];
    [mine(Some(false)), mine(None), pl.hand.len() as i64, i64::from(pl.life), pl.graveyard.len() as i64]
}

type Claim = Result<Option<Box<dyn Fn(&Layer) -> bool>>, String>;

/// Whether the state after the step shows what the option said. `Ok(Some)`: it can be told
/// only later. The two layers: before the step, and right after it, before anything else.
fn says(b: &Layer, o: &Opt, w: Waiting, a: &Layer) -> Claim {
    let (sb, d) = (eng::shown(&b.engine), decision(b));
    let who = b.engine.controlled_player().unwrap_or(d.player);
    let me = usize::from(who.0);
    let over = a.engine.current().is_over();
    let sa = eng::shown(&a.engine);
    let choice = |k: u32| &d.options[k as usize];
    let first = match &o.mv {
        Move::Engine(k) => Some(choice(*k)),
        Move::Pay(l) | Move::Way(l) => Some(choice(l[0])),
        _ => None,
    };
    let later = |f: Box<dyn Fn(&Layer) -> bool>| Ok(Some(f));
    let sure = |yes: bool, what: &str| if yes || over { Ok(None) } else { Err(what.to_string()) };
    // Gone from where it was, tapped, or without a counter it had: what a cost does to a card.
    let used = |id: Id| -> Box<dyn Fn(&Layer) -> bool> {
        let was = at(b, sb, id).map(|x| (x.zone, x.tapped, x.counters.iter().map(|c| c.1).sum::<u32>(), b.object(sb, id)));
        Box::new(move |l: &Layer| {
            let s = eng::shown(&l.engine);
            let now = at(l, s, id).map(|x| (x.zone, x.tapped, x.counters.iter().map(|c| c.1).sum::<u32>(), l.object(s, id)));
            match (was, now) {
                (Some(x), Some(y)) => x.0 != y.0 || x.3 != y.3 || !x.1 && y.1 || x.2 > y.2,
                (Some(_), None) => true,
                (None, _) => false,
            }
        })
    };
    match &o.act {
        Act::Pass => sure(first == Some(&Choice::Pass) && sb.players[me].hand.iter().all(|h| sb.serial(*h).and_then(|n| sa.by_serial(n)).is_none_or(|x| sa.objects[x].zone != Zone::Stack)), "a pass casts something"),
        Act::PlayLand(id) => {
            let before = zone(b, sb, *id).ok_or("a land from nowhere")?;
            if before == Zone::Battlefield || before == Zone::Stack {
                return Err(format!("a land played from {before:?}"));
            }
            let (id, n) = (*id, sb.players[me].lands_played_this_turn);
            later(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                s.players[me].lands_played_this_turn == n + 1 && at(l, s, id).is_none_or(|x| x.zone == Zone::Battlefield && x.controller == who || x.zone != before)
            }))
        }
        Act::Cast(id) => {
            if let Some(c) = &a.memory.casting {
                return sure(a.id(a.engine.state(), c.card) == Some(*id), "the way to cast is asked of another card");
            }
            if zone(b, sb, *id) == Some(Zone::Stack) {
                return Err("a card cast that is on the stack already".into());
            }
            let id = *id;
            later(Box::new(move |l| at(l, eng::shown(&l.engine), id).is_some_and(|x| x.zone == Zone::Stack && x.controller == who && x.ability.is_none())))
        }
        Act::Foretell(id) => sure(zone(a, sa, *id) == Some(Zone::Exile), "foretold, not exiled"),
        Act::FaceDown(id) => {
            let id = *id;
            later(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                at(l, s, id).is_some_and(|x| x.zone == Zone::Stack && s.pool.is_face_down(x.def))
            }))
        }
        Act::TurnFaceUp(id) => {
            let id = *id;
            if !at(b, sb, id).is_some_and(|x| sb.pool.is_face_down(x.def)) {
                return Err("turned up, and it wasn't face down".into());
            }
            later(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                at(l, s, id).is_none_or(|x| !s.pool.is_face_down(x.def))
            }))
        }
        Act::Unlock { room, right } => {
            let (id, right) = (*room, *right);
            sure(first == Some(&Choice::Unlock { obj: b.object(sb, id).expect("the room"), door: right.into() }), "another door")
        }
        Act::Activate { source, .. } | Act::Crew { of: source, with: None } | Act::Station { of: source, with: None } | Act::Saddle { of: source, with: None } => {
            if let Some(p) = &a.memory.paying {
                return sure(a.id(a.engine.state(), p.source) == Some(*source), "another card's payment is asked for");
            }
            let ability = match first {
                Some(Choice::Activate { ability, .. }) => *ability,
                Some(Choice::Suspend(_) | Choice::Plot(_)) => return sure(zone(a, sa, *source) == Some(Zone::Exile), "not exiled"),
                c => return Err(format!("used by {c:?}")),
            };
            let from = b.object(sb, *source);
            let had: Vec<ObjId> = sb.stack.clone();
            let index = if let Act::Activate { index, .. } = o.act { Some(index) } else { None };
            // (A card elsewhere doesn't list what it is given.)
            if let (Some(i), Some(from)) = (index, from.filter(|f| sb.objects[*f].zone == Zone::Battlefield)) {
                // The place among the abilities phase would list, counted here by itself.
                let c = sb.characteristics(from).ok_or("no such card")?;
                let listed: Vec<_> = c.abilities.iter().copied().filter(|x| cards().ability(*x).listed).collect();
                let place = listed.iter().position(|x| *x == ability).ok_or("an ability it doesn't have")?;
                let shared = (1..=place).filter(|&k| cards().ability(listed[k]).color && cards().ability(listed[k - 1]).color).count();
                if place - shared != i as usize {
                    return Err(format!("ability {i} is the {}th", place - shared));
                }
            }
            later(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                s.stack.iter().filter(|x| !had.contains(x)).any(|x| s.objects[*x].ability.is_some_and(|y| Some(y.source) == from && y.ability == ability) && s.objects[*x].controller == who)
            }))
        }
        Act::Crew { with: Some(id), .. } | Act::Station { with: Some(id), .. } | Act::Saddle { with: Some(id), .. } => later(used(*id)),
        Act::Mulligan { again } => sure(a.memory.mulligans[me] == b.memory.mulligans[me] + u32::from(*again), "mulligans miscounted"),
        Act::Target(t) => {
            let place = |t: &Tgt| match t {
                Tgt::Card(id) => b.object(sb, *id).map(Target::Object),
                Tgt::Player(p) => Some(Target::Player(PlayerId(*p))),
            };
            let aim = match t {
                Some(t) => Some(place(t).ok_or("a target that isn't there")?),
                None => None,
            };
            match d.kind {
                K::ChooseTarget { spell, .. } => {
                    let targets = |s: &GameState| s.objects.get(spell).map(|x| x.targets.to_vec());
                    // (What is paid can make a question of its own: an Aura comes back.)
                    let now = eng::shown(&a.engine);
                    let (x, y) = (targets(b.engine.state()).unwrap_or_default(), targets(now));
                    match (aim, y) {
                        (_, None) => sure(false, "what targets has gone"),
                        // A trigger goes on the stack with its last target, a spell has it from the start.
                        (Some(t), Some(y)) => {
                            // What is sacrificed or exiled to pay for it may be the target (CR 601.2c, h).
                            let paid = |n: &Target| matches!(t, Target::Object(o) if now.objects.get(o).is_none() && (n.is_none() || matches!(n, Target::Object(n) if a.id(now, *n) == b.id(sb, o))));
                            sure(y.get(x.len()).map_or_else(|| paid(&Target::none()), |now| *now == t || paid(now)) && y.iter().skip(x.len() + 1).all(|t| t.is_none()), "the spell's next target is another")
                        }
                        (None, Some(y)) => sure(y[x.len().min(y.len())..].iter().all(|t| t.is_none()), "no target, and one more"),
                    }
                }
                K::CopyTarget { spell, index } => match (aim, first) {
                    // (What it was aimed at may be gone: it can keep it, by the same number.)
                    (Some(t), Some(Choice::Target(t2))) if t == *t2 || matches!((t2, &o.act), (Target::Object(o), Act::Target(Some(Tgt::Card(id)))) if b.id(sb, *o) == Some(*id)) => {
                        let t = *t2;
                        later(Box::new(move |l| eng::shown(&l.engine).objects.get(spell).is_none_or(|x| x.targets.get(index) == Some(&t))))
                    }
                    // A token that is no more can be kept, not named.
                    (None, Some(Choice::Target(t2 @ Target::Object(o)))) if b.id(sb, *o).is_none_or(|id| b.object(sb, id).is_none()) => {
                        let t = *t2;
                        later(Box::new(move |l| eng::shown(&l.engine).objects.get(spell).is_none_or(|x| x.targets.get(index) == Some(&t))))
                    }
                    _ => Err("a copy with another target, or without one".into()),
                },
                // The legend rule may take it at once.
                K::ChooseCopy if t.and_then(|t| if let Tgt::Card(id) = t { b.object(sb, id) } else { None }).is_some_and(|o| sb.pool.get(sb.objects[o].card).printed.as_ref().is_some_and(|p| p.supertypes.contains(antikythera_core::card::Supertype::Legendary))) => Ok(None),
                K::ChooseCopy => {
                    let def = t.and_then(|t| if let Tgt::Card(id) = t { at(b, sb, id).map(|x| x.def) } else { None });
                    let old = sb.battlefield.clone();
                    later(Box::new(move |l| {
                        let s = eng::shown(&l.engine);
                        def.is_none_or(|d| s.battlefield.iter().any(|x| s.objects[*x].def == d && (!old.contains(x) || s.objects[*x].card != d)))
                    }))
                }
                K::ChooseCard if w == Waiting::ReturnAsAuraTarget => {
                    let old: Vec<ObjId> = aim.map_or(vec![], |t| sb.battlefield.iter().copied().filter(|x| sb.objects[*x].attached_to.map(Target::Object) == Some(t)).collect());
                    later(Box::new(move |l| {
                        let s = eng::shown(&l.engine);
                        s.battlefield.iter().any(|x| !old.contains(x) && s.objects[*x].attached_to.map(Target::Object) == aim)
                    }))
                }
                _ => Err(format!("a target at {}", kind(d))),
            }
        }
        Act::Select(picked) => selects(b, picked, w, a, first, &used),
        Act::Legend(id) => {
            let id = *id;
            let twins: Vec<Id> = sb.battlefield.iter().filter(|x| sb.objects[**x].controller == who && sb.name_of(**x) == sb.name_of(b.object(sb, id).expect("the legend"))).filter_map(|x| b.id(sb, *x)).filter(|x| *x != id).collect();
            later(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                zone(l, s, id) == Some(Zone::Battlefield) && twins.iter().all(|t| zone(l, s, *t) != Some(Zone::Battlefield))
            }))
        }
        Act::X(n) => {
            let n = *n;
            match d.kind {
                K::ChooseX { spell } => sure(a.engine.state().x_of(spell) == n, "another X"),
                K::Multikicker { spell } => sure(a.engine.state().objects[spell].cast.kicks() == n, "kicked another number of times"),
                K::Replicate { spell } => sure(a.engine.state().objects[spell].cast.replicated() == n, "replicated another number of times"),
                // How many of a cost's symbols are paid with life, how many counters go.
                _ => sure(first == Some(&Choice::X(n)), "another number"),
            }
        }
        Act::Modes(m) => {
            let K::ChooseMode { spell } = d.kind else { return Err("modes at another question".into()) };
            let Some(Choice::Mode(i)) = first else { return Err("no mode".into()) };
            let modes = b.engine.state().modes_of(spell).ok_or("no modes")?;
            let (said, theirs) = (texts(&modes[*i].text), printed(modes));
            let ours: Vec<&str> = m.iter().map(|k| theirs[*k as usize]).collect();
            if ours != said {
                return Err(format!("modes {m:?} aren't {said:?}"));
            }
            sure(a.engine.state().objects.get(spell).is_some_and(|x| usize::from(x.cast.mode()) == *i), "another mode is on the stack")
        }
        Act::OptionalCost(k) => {
            let flag = |spell: ObjId| a.engine.state().objects.get(spell).map(|x| x.cast);
            let yes = *k == 0;
            match d.kind {
                K::Kicker { spell } => {
                    // With two kickers it is asked twice.
                    let was = b.engine.state().objects[spell].cast;
                    sure(flag(spell).is_some_and(|c| ((c.kicked(), c.kicks()) != (was.kicked(), was.kicks())) == yes), "kicked or not is the other way round")
                }
                K::ChooseAdditionalCost { spell } => sure(flag(spell).is_some_and(|c| c.other_cost() == (*k == 1)), "the other cost is paid"),
                K::Offspring { spell } => sure(flag(spell).is_some_and(|c| c.offspring() == yes), "offspring or not is the other way round"),
                K::OptionalCost { spell } => sure(flag(spell).is_some_and(|c| c.optional_paid() == yes), "paid or not is the other way round"),
                K::Buyback { spell } => sure(flag(spell).is_some_and(|c| c.bought_back() == yes), "bought back or not is the other way round"),
                K::PriorityAction => sure(matches!(first, Some(Choice::CastAlt(_))) == yes, "the offered cost is the printed one"),
                _ => sure(matches!(first, Some(Choice::Accept)) == yes, "yes is no"),
            }
        }
        Act::AlternativeCast(other) => sure(matches!(first, Some(Choice::Cast(_) | Choice::CastFace { .. } | Choice::CastPermitted(_))) != *other, "the printed cost is the other one"),
        Act::AdventureFace(creature) => sure(matches!(first, Some(Choice::CastFace { .. })) != *creature, "the other half"),
        Act::CastVariant(_) | Act::ModalFace(_) | Act::Branch(_) | Act::Replacement(_) | Act::Other(_) => Ok(None),
        Act::Optional(yes) => sure(first == Some(if *yes { &Choice::Accept } else { &Choice::Decline }), "yes is no"),
        Act::PayUnless(yes) => {
            // Who doesn't pay taps nothing for it; who pays has less of something.
            let (yes, was) = (*yes, wealth(sb, who));
            let lands: Vec<Id> = sb.battlefield.iter().filter(|x| sb.objects[**x].controller == who && !sb.objects[**x].tapped).filter_map(|x| b.id(sb, *x)).collect();
            later(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                let now = wealth(s, who);
                let tapped = lands.iter().any(|x| at(l, s, *x).is_some_and(|o| o.zone == Zone::Battlefield && o.tapped));
                if yes { tapped || (0..4).any(|i| now[i] < was[i]) } else { !tapped }
            }))
        }
        Act::UnlessBranch(which) => {
            let (which, was) = (*which, wealth(sb, who));
            let gone: Vec<_> = sb.battlefield.iter().map(|o| (*o, sb.name_of(*o).to_string())).collect();
            let labelled = !d.labels.is_empty() || matches!(d.kind, K::PayOrCounter { .. });
            if labelled {
                return Ok(None);
            }
            later(Box::new(move |l| {
                let now = wealth(eng::shown(&l.engine), who);
                if var("STEPS").is_some() {
                    let s = eng::shown(&l.engine);
                    println!("AT    {which:?}: {was:?} {now:?} gone {:?}, {:?}, stack {}", gone.iter().filter(|o| !s.battlefield.contains(&o.0)).collect::<Vec<_>>(), s.step, s.stack.len());
                }
                match which {
                    Some(0) => now[1] < was[1],
                    Some(1) => now[2] < was[2],
                    Some(_) => now[3] < was[3],
                    // The life lost may take a creature along (Elenda, Saint of Dusk).
                    None => now[2] == was[2] && (now[1] == was[1] || now[3] < was[3]),
                }
            }))
        }
        Act::TopOrBottom(top) => {
            // It lies there now, and didn't before.
            let end = |s: &GameState, p: usize| { let l = &s.players[p].library; (if *top { l.last() } else { l.first() }).copied() };
            sure((0..2).any(|p| end(sa, p).is_some() && end(sa, p) != end(sb, p)), "nothing new at that end of a library")
        }
        Act::Named(t) => {
            let name = t.0.to_string();
            let old: Vec<(ObjId, Chosen)> = sb.objects.iter().map(|(id, x)| (id, x.chosen)).collect();
            later(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                let says = |c: Chosen| match c {
                    Chosen::Subtype(t) => s.pool.subtype_name(t) == name,
                    Chosen::Color(c) => format!("{c:?}") == name,
                    _ => false,
                };
                s.objects.iter().any(|(id, x)| says(x.chosen) && !old.contains(&(id, x.chosen)))
            }))
        }
        Act::ManaColor(k) => sure(matches!(first, Some(Choice::Color(c)) if *c as u8 == *k), "another colour"),
        Act::FreeCast(c) => {
            let K::CastFromExile { card } = d.kind else {
                return match c {
                    Some(c) => later(used(*c)),
                    None => Ok(None),
                };
            };
            sure(c.is_none_or(|c| b.id(sb, card) == Some(c)) && (first == Some(&Choice::Accept)) == c.is_some(), "another card is cast")
        }
        Act::Damage { unblocked, to, trample } => {
            let Move::Damage(mv) = &o.mv else { return Err("no damage".into()) };
            let q = eng::damage_question(b.engine.state()).ok_or("no damage to split")?;
            let sum: u32 = mv.iter().map(|x| x.1).sum();
            let creatures: Vec<(Option<Id>, u32)> = mv.iter().filter(|x| q.slots.iter().any(|s| s.0 == x.0)).map(|x| (if let Target::Object(o) = x.0 { b.id(sb, o) } else { None }, x.1)).collect();
            let said: Vec<(Option<Id>, u32)> = to.iter().filter(|x| x.1 > 0).map(|x| (Some(x.0), x.1)).collect();
            sure(sum == q.power && (*unblocked || creatures == said && sum - creatures.iter().map(|x| x.1).sum::<u32>() == *trample), "other damage")
        }
        Act::BlockerDamage(to) => {
            let Move::Damage(mv) = &o.mv else { return Err("no damage".into()) };
            let made: Vec<_> = mv.iter().map(|x| (if let Target::Object(o) = x.0 { b.id(sb, o) } else { None }, x.1)).collect();
            sure(made == to.iter().filter(|x| x.1 > 0).map(|x| (Some(x.0), x.1)).collect::<Vec<_>>(), "other damage")
        }
        Act::Distribute(to) => {
            let K::Divide { spell } = d.kind else { return Err("divided at another question".into()) };
            let s = a.engine.state();
            let parts = s.divisions.iter().find(|x| x.0 == spell).map(|x| x.1.clone());
            let targets: Vec<Option<Target>> = to.iter().map(|x| match x.0 { Tgt::Card(id) => b.object(sb, id).map(Target::Object), Tgt::Player(p) => Some(Target::Player(PlayerId(p))) }).collect();
            let has = s.objects.get(spell).map(|x| x.targets.iter().rev().take(to.len()).rev().map(|t| Some(*t)).collect::<Vec<_>>());
            sure(parts == Some(to.iter().map(|x| x.1).collect()) && has == Some(targets), "divided another way")
        }
        // Held against the first question of the order: `Order`.
        Act::OrderTriggers(_) => Ok(None),
        Act::Targets(_) | Act::Cancel | Act::StartingPlayer(_) => Err("never offered here".into()),
    }
}

/// Cards picked: what becomes of them goes by the question.
fn selects(b: &Layer, picked: &[Id], w: Waiting, a: &Layer, first: Option<&Choice>, used: &dyn Fn(Id) -> Box<dyn Fn(&Layer) -> bool>) -> Claim {
    let (sb, sa, d) = (eng::shown(&b.engine), eng::shown(&a.engine), decision(b));
    let who = b.engine.controlled_player().unwrap_or(d.player);
    let me = usize::from(who.0);
    let object = match first {
        Some(Choice::Target(Target::Object(o)) | Choice::Sacrifice(o) | Choice::Bottom(o) | Choice::Discard { card: o, .. }) => Some(*o),
        _ => None,
    };
    match (d.kind, picked) {
        (K::Bottom, [id]) => {
            let same = zone(a, sa, *id) == Some(Zone::Library) || a.engine.current().is_over();
            if same { Ok(None) } else { Err("put on the bottom, and it isn't in the library".into()) }
        }
        (K::Scry { .. } | K::Surveil { .. }, kept) => {
            let looked = d.options.iter().filter_map(|c| if let Choice::ScryBottom(l) | Choice::SurveilGraveyard(l) = c { Some(l) } else { None }).max_by_key(|l| l.len()).expect("options");
            let surveil = matches!(d.kind, K::Surveil { .. });
            let owner = sb.objects[looked[0]].owner;
            let top: Vec<Id> = sb.players[usize::from(owner.0)].library.iter().rev().filter(|x| looked.contains(x)).filter_map(|x| b.id(sb, *x)).collect();
            if !kept.iter().eq(top.iter().filter(|x| kept.contains(x))) || top.len() != looked.len() {
                return Err("what is kept isn't said in the order it lies".into());
            }
            let go: Vec<Id> = top.iter().copied().filter(|x| !kept.contains(x)).collect();
            // Kept: above everything else of the library that is left, unless it has been
            // drawn since; the order is asked next (below). With more than four cards the
            // question comes card by card.
            let (kept, more) = (kept.to_vec(), looked.len() == 1);
            Ok(Some(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                let library = &s.players[usize::from(owner.0)].library;
                let depth = |id: Id| l.object(s, id).and_then(|o| library.iter().rev().position(|x| *x == o));
                kept.iter().all(|k| depth(*k).is_none_or(|n| n < kept.len() || more))
                    // (Progenitus is shuffled into the library instead.)
                    && go.iter().all(|x| l.object(s, *x).is_some_and(|o| s.pool.get(s.objects[o].card).oracle_text.contains("graveyard from anywhere")) || depth(*x).is_none_or(|n| !surveil && (n + go.len() >= library.len() || more)))
            })))
        }
        (K::SearchLibrary, [id]) => {
            // A copy of it may be named instead; the card that goes is of the same name.
            let found = object.ok_or("nothing found")?;
            let (ours, theirs) = (at(b, sb, *id).ok_or("no such card")?, &sb.objects[found]);
            if (ours.def, ours.zone, ours.owner) != (theirs.def, theirs.zone, theirs.owner) {
                return Err("another card is found".into());
            }
            if w == Waiting::SearchChoice && theirs.zone == Zone::Library {
                let library = &sb.players[usize::from(theirs.owner.0)].library;
                let copies = library.iter().filter(|x| sb.objects[**x].def == theirs.def).filter_map(|x| b.id(sb, *x)).min();
                if copies != Some(*id) && sb.search_limit(who) >= library.len() {
                    return Err("the copy named isn't the one with the lowest number".into());
                }
            } else if b.id(sb, found) != Some(*id) {
                return Err("another copy than the one seen".into());
            }
            let (n, from) = (b.id(sb, found).ok_or("no number")?, theirs.owner);
            let was = sb.players[usize::from(from.0)].library.iter().rev().position(|x| *x == found);
            Ok(Some(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                let now = l.object(s, n).and_then(|o| s.players[usize::from(from.0)].library.iter().rev().position(|x| *x == o));
                // It has left, or lies on top now (Campus Guide).
                now.is_none() || now == Some(0) || now != was
            })))
        }
        (_, []) => Ok(None),
        (K::ChooseCard, [id]) if w == Waiting::LibraryTopArrangement => {
            // It lies above the others that are left, on top or at the bottom.
            let id = *id;
            let others: Vec<Id> = d.options.iter().filter_map(|c| if let Choice::Target(Target::Object(o)) = c { b.id(sb, *o) } else { None }).filter(|x| *x != id).collect();
            if object.and_then(|o| b.id(sb, o)) != Some(id) {
                return Err("another card".into());
            }
            Ok(Some(Box::new(move |l| {
                let s = eng::shown(&l.engine);
                let depth = |id: Id| l.object(s, id).and_then(|o| s.players[usize::from(who.0)].library.iter().rev().position(|x| *x == o));
                others.iter().all(|x| match (depth(id), depth(*x)) { (Some(a), Some(b)) => a < b, (Some(_), None) => false, _ => true })
            })))
        }
        (K::ChooseCard, [id]) if matches!(w, Waiting::SeparatePilesPartition | Waiting::CategoryChoice) => if object.and_then(|o| b.id(sb, o)) == Some(*id) { Ok(None) } else { Err("another card".into()) },
        (K::PriorityAction, [id]) => {
            // What pays for an ability: the engine names it a sacrifice or a discard.
            let Some(Choice::Activate { sacrifice, discard, .. }) = first else { return Err(format!("paid by {first:?}")) };
            let n = Some(*id);
            if sacrifice.and_then(|o| b.id(sb, o)) != n && discard.and_then(|o| b.id(sb, o)) != n {
                return Err("another card pays".into());
            }
            Ok(if a.memory.paying.is_some() { None } else { Some(used(*id)) })
        }
        (_, [id]) => {
            let _ = me;
            if object.is_some_and(|o| b.id(sb, o) != Some(*id)) {
                return Err("another card is picked".into());
            }
            Ok(Some(used(*id)))
        }
        _ => Err(format!("{} cards at {}", picked.len(), kind(d))),
    }
}

fn texts(mode: &str) -> Vec<&str> {
    mode.split(" + ").filter(|t| *t != "no mode").collect()
}

/// The single modes in the order they are printed, which is that of the sets of one if
/// there are any, else of the sets of two as the engine lists them.
fn printed(modes: &[antikythera_core::card::Mode]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for t in modes.iter().flat_map(|m| texts(&m.text)) {
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// The triggers of one question of order, as they were at the first.
#[derive(Default)]
struct Order {
    first: Vec<PendingTrigger>,
    picked: Vec<u32>,
}

impl Order {
    /// At a question of order, before the step.
    fn see(&mut self, l: &Layer) {
        let d = decision(l);
        let s = eng::shown(&l.engine);
        let now: Vec<PendingTrigger> = d.options.iter().map(|c| if let Choice::Trigger(i) = c { s.pending_triggers[*i] } else { panic!("{c:?}") }).collect();
        let left: Vec<&PendingTrigger> = self.first.iter().enumerate().filter(|(i, _)| !self.picked.contains(&(*i as u32))).map(|x| x.1).collect();
        if left.len() != now.len() || left.iter().zip(&now).any(|(a, b)| **a != *b) {
            *self = Order { first: now, picked: vec![] };
        }
    }

    fn take(&mut self, l: &Layer, order: &[u32], a: &Layer) -> Result<(), String> {
        let n = self.picked.len();
        let last = order.len() == self.first.len();
        if order.len() != n + 1 + usize::from(last) || order[..n] != self.picked[..] {
            return Err(format!("the order {order:?} doesn't go on from {:?}", self.picked));
        }
        let this = self.first[order[n] as usize].ability;
        self.picked.push(order[n]);
        // It is on the stack, or asks for its targets there, or had none and is gone.
        let (s, was) = (eng::shown(&a.engine), eng::shown(&l.engine));
        let new: Vec<_> = s.stack.iter().filter(|x| !was.stack.contains(x)).filter_map(|x| s.objects[*x].ability).collect();
        let there = new.first().is_none_or(|x| (x.ability, x.source, x.trigger_obj) == (this.ability, this.source, this.trigger_obj));
        // One without anything to target is removed instead (rule 603.3d).
        let ability = s.pool.ability(this.ability);
        let aims = !ability.targets().is_empty() || matches!(ability.effects(), [antikythera_core::card::Effect::Modes(_)]);
        if there || aims { Ok(()) } else { Err(format!("another trigger went on the stack: {} for {}", new.first().map_or("none", |x| &s.pool.get(x.def).name), s.pool.get(this.def).name)) }
    }
}

/// The engine's options behind an option of the layer, its payments and ways walked through.
fn leaves(l: &Layer, mv: &Move, out: &mut Vec<u32>) -> Result<(), String> {
    match mv {
        Move::Engine(k) => out.push(*k),
        Move::Pay(_) | Move::Way(_) => {
            let mut next = l.clone();
            next.take(mv)?;
            if next.settle(next.counts.steps) != Status::Ask(decision(l).player.0) {
                return Err("a question of payment or way without a choice".into());
            }
            let acts = next.options();
            if acts.len() < 2 || acts.windows(2).any(|w| w[0].act >= w[1].act) {
                return Err(format!("{:?}: {acts:?}", next.waiting()));
            }
            for o in acts {
                leaves(&next, &o.mv, out)?;
            }
        }
        _ => return Err(format!("{mv:?} among options")),
    }
    Ok(())
}

fn makes_mana(s: &GameState, c: &Choice) -> bool {
    let Choice::Activate { ability, .. } = c else { return false };
    match s.pool.ability(*ability) {
        AbilityDef::Activated(a) => a.is_mana_ability(),
        AbilityDef::TapForMana(..) | AbilityDef::SacForMana(..) | AbilityDef::RestrictedMana { .. } => true,
        _ => false,
    }
}

/// The splits of damage offered are allowed, and whatever the damage is enough to kill
/// together can be killed by one of them (all splits there are would be too many: the
/// design has the short list).
fn divisions(l: &Layer) -> Result<(), String> {
    let q = eng::damage_question(l.engine.state()).ok_or("no damage to split")?;
    let options = l.options();
    let splits: Vec<&Vec<(Target, u32)>> = options.iter().map(|o| if let Move::Damage(s) = &o.mv { s } else { panic!("{o:?}") }).collect();
    if let Some(e) = splits.iter().find_map(|s| eng::check_damage(&l.engine, s).err()) {
        return Err(format!("a split isn't allowed: {e:?}"));
    }
    if q.as_unblocked.is_some() != options.iter().any(|o| matches!(o.act, Act::Damage { unblocked: true, .. })) {
        return Err("as though it weren't blocked: offered and not allowed, or not offered".into());
    }
    // The short list ends after eight sets of creatures, and looks at eight creatures.
    if q.slots.len() > 8 || options.len() > 8 {
        return Ok(());
    }
    let kills = |s: &[(Target, u32)]| (0..q.slots.len()).filter(|&i| s.iter().any(|x| x.0 == q.slots[i].0 && x.1 >= q.slots[i].1)).fold(0u32, |m, i| m | 1 << i);
    let ours: Vec<u32> = splits.iter().map(|s| kills(s)).collect();
    let can = |m: u32| (0..q.slots.len()).filter(|i| m >> i & 1 == 1).map(|i| q.slots[i].1).sum::<u32>() <= q.power;
    match (1..1u32 << q.slots.len()).find(|&m| can(m) && !ours.iter().any(|o| o & m == m)) {
        Some(m) => Err(format!("creatures {m:b} of {:?} could die by {} together and no split does it", q.slots.iter().map(|s| s.1).collect::<Vec<_>>(), q.power)),
        None => Ok(()),
    }
}

/// Every option of the engine's is behind one of ours, once.
fn complete(l: &Layer) -> Result<(), String> {
    if matches!(decision(l).kind, K::AssignCombatDamage { .. }) {
        return divisions(l);
    }
    if l.memory.paying.is_some() || l.memory.casting.is_some() {
        return Ok(()); // Walked through at the question before.
    }
    let (s, d) = (eng::shown(&l.engine), decision(l));
    let mut got = Vec::new();
    for o in l.options() {
        leaves(l, &o.mv, &mut got)?;
    }
    let mut once = got.clone();
    once.sort_unstable();
    once.dedup();
    if once.len() != got.len() {
        return Err("an option of the engine's twice".into());
    }
    for (k, c) in (0u32..).zip(&d.options) {
        let twin = d.options[..k as usize].contains(c);
        let left_out = makes_mana(s, c) || twin || matches!(c, Choice::X(n) if *n > 30) || matches!(c, Choice::Subtype(_) if d.options.len() > 63);
        if once.binary_search(&k).is_err() && !left_out {
            return Err(format!("{} isn't offered", variant(c)));
        }
        if once.binary_search(&k).is_ok() && makes_mana(s, c) {
            return Err("a mana ability is offered".into());
        }
    }
    Ok(())
}

fn variant(c: &Choice) -> String {
    let text = format!("{c:?}");
    text.split(['(', ' ', '{']).next().expect("a name").to_string()
}

/// The engine's own list at an attack or block, and whether it is whole.
fn listed(l: &Layer) -> (Vec<Choice>, bool) {
    let mut e = l.engine.clone();
    let d = e.list_options();
    let whole = d.options.iter().all(|c| matches!(c, Choice::Attackers(_) | Choice::Blocks(_)));
    (d.options.clone(), whole)
}

/// Whole declarations of the engine's list go through as they are and can be put together
/// from the questions; whatever else is put together is made legal.
fn declarations(l: &Layer, r: &mut ChaCha8Rng, seen: &mut Seen) -> Result<(), String> {
    let s = l.engine.state();
    let asks = from_aky::declare(l);
    let may = |x: Id, at: Option<Id>| asks.asks.iter().any(|a| a.0 == x && a.1.contains(&at));
    let id = |o: ObjId| l.id(s, o).expect("a creature");
    let (all, whole) = listed(l);
    if !whole {
        seen.count("declarations too many to list");
        return Ok(());
    }
    let you = Target::Player(s.opponent(s.active_player));
    let some: Vec<&Choice> = all.choose_multiple(r, 6).collect();
    for c in &all {
        match c {
            Choice::Attackers(set) => {
                if let Some(x) = set.iter().find(|x| !asks.asks.iter().any(|a| a.0 == id(**x))) {
                    if eng::attack_tax(s, &[(*x, you)]) == 0 {
                        return Err(format!("{} could attack and isn't asked", s.name_of(*x)));
                    }
                }
            }
            Choice::Blocks(set) => {
                if let Some((x, _)) = set.iter().find(|(x, y)| !may(id(*x), Some(id(*y)))) {
                    if eng::block_tax(s, set) == 0 {
                        return Err(format!("{} could block that and isn't asked", s.name_of(*x)));
                    }
                }
            }
            _ => {}
        }
    }
    for c in some {
        let (attacks, blocks, made) = match c {
            Choice::Attackers(set) => {
                let to: Vec<(ObjId, Target)> = set.iter().map(|x| (*x, *eng::attack_targets(s, *x).choose(r).expect("something to attack"))).collect();
                if eng::attack_tax(s, &to) > 0 || eng::check_attackers(&l.engine, &to).is_err() {
                    continue;
                }
                let wish: Vec<(Id, Option<Id>)> = to.iter().map(|(x, t)| (id(*x), if let Target::Object(o) = t { Some(id(*o)) } else { None })).collect();
                if let Some(w) = wish.iter().find(|w| !may(w.0, w.1)) {
                    return Err(format!("{:?} could attack {:?} and isn't asked", w.0, w.1.is_some()));
                }
                let mut to = to;
                to.sort_unstable_by_key(|x| x.0);
                (wish, vec![], Move::Attack(to))
            }
            Choice::Blocks(set) => {
                if eng::block_tax(s, set) > 0 {
                    continue;
                }
                let mut set = set.clone();
                set.sort_unstable();
                (vec![], set.iter().map(|(x, y)| (id(*x), id(*y))).collect(), Move::Block(set))
            }
            _ => unreachable!("whole"),
        };
        seen.count("declarations of the engine's list");
        let ours = l.complete(&attacks, &blocks)?;
        if ours != made {
            return Err(format!("a legal declaration is changed: {made:?} to {ours:?}"));
        }
    }
    Ok(())
}

/// What was answered without a question had one answer. `b`: the question.
fn rightly_silent(b: &Layer, a: &Layer) -> Result<&'static str, String> {
    let (s, d) = (b.engine.state(), decision(b));
    if a.counts.silent > b.counts.silent {
        let nobody = s.step == Step::DeclareAttackers && s.combat.as_ref().is_none_or(|c| c.attackers.is_empty() && c.left_attackers.is_empty());
        let passed = a.engine.history().last().map(|k| &d.options[*k as usize]) == Some(&Choice::Pass);
        let quiet = d.kind == K::PriorityAction && s.stack.is_empty() && passed;
        return if quiet && (nobody || s.step == Step::Draw && s.turn_number == 1) {
            Ok("silent")
        } else if d.options.iter().all(|c| *c == Choice::Pass || makes_mana(s, c)) {
            Ok("silent, only to pass")
        } else {
            Err(format!("priority passed in silence in {:?}, though there was an attack", s.step))
        };
    }
    match d.kind {
        K::DeclareAttackers | K::DeclareBlockers => {
            let (all, _) = listed(b);
            let free = |c: &&Choice| match c {
                Choice::Attackers(set) => set.iter().all(|x| eng::attack_targets(s, *x).iter().any(|t| eng::attack_tax(s, &[(*x, *t)]) == 0)),
                Choice::Blocks(set) => eng::block_tax(s, set) == 0,
                _ => true,
            };
            if all.iter().filter(free).count() > 1 {
                return Err(format!("{} without a question, of {} ways", kind(d), all.len()));
            }
            Ok("forced declaration")
        }
        K::AssignCombatDamage { .. } => Ok("forced split"),
        K::ChooseType => Ok("forced type"),
        _ => {
            let mut real: Vec<&Choice> = d.options.iter().filter(|c| !makes_mana(eng::shown(&b.engine), c)).collect();
            real.dedup();
            // Of equal cards found, which one goes where is no question.
            let def = |c: &Choice| if let Choice::Target(Target::Object(o)) = c { s.objects.get(*o).filter(|o| o.zone == Zone::Library).map(|o| o.def) } else { None };
            if d.kind == K::SearchLibrary && real.iter().all(|c| def(c).is_some() && def(c) == def(real[0])) {
                return Ok("equal cards found");
            }
            if real.len() == 1 { Ok("forced") } else { Err(format!("{} answered without a question, {} ways", kind(d), real.len())) }
        }
    }
}

// ---------------------------------------------------------------- the games

fn format_cards() -> &'static Vec<CardRef> {
    static ALL: OnceLock<Vec<CardRef>> = OnceLock::new();
    ALL.get_or_init(|| mtg_ai::ctx::ctx().vocab.names.iter().filter_map(|n| cards().deck(std::slice::from_ref(n)).ok()).flatten().collect())
}

fn pool_cards() -> &'static Vec<CardRef> {
    static ALL: OnceLock<Vec<CardRef>> = OnceLock::new();
    ALL.get_or_init(|| {
        let pool = &cards().pool;
        pool.iter().filter(|(_, d)| !d.token && !d.emblem && d.printed.is_some()).filter_map(|(_, d)| cards().deck(std::slice::from_ref(&d.name)).ok()).flatten().collect()
    })
}

fn basics() -> Vec<CardRef> {
    cards().deck(&["Plains", "Island", "Swamp", "Mountain", "Forest"].map(String::from)).expect("basic lands")
}

fn deck(r: &mut ChaCha8Rng, how: &str) -> Vec<CardRef> {
    static HUMAN: OnceLock<Vec<Vec<CardRef>>> = OnceLock::new();
    let (pool, lands) = (&cards().pool, basics());
    let mut out: Vec<CardRef> = Vec::new();
    match how {
        "human" => {
            let decks = HUMAN.get_or_init(|| {
                let text = std::fs::read_to_string(var("MTG_HUMAN_DECKS").expect("MTG_HUMAN_DECKS: the file of human decks")).expect("the decks");
                text.lines().filter_map(|l| {
                    let v: serde_json::Value = serde_json::from_str(l).expect("a deck");
                    cards().deck(&serde_json::from_value::<Vec<String>>(v["deck"].clone()).expect("names")).ok()
                }).collect()
            });
            return decks.choose(r).expect("decks").clone();
        }
        "two" => {
            let two = [r.random_range(0..5usize), r.random_range(0..5usize)];
            let fits = |c: &&CardRef| pool.get(**c).printed.as_ref().is_some_and(|p| !p.types.contains(CardType::Land) && p.colors.iter().all(|x| two.contains(&(x as usize))));
            let mine: Vec<CardRef> = format_cards().iter().filter(fits).copied().collect();
            out.extend((0..23).map(|_| *mine.choose(r).expect("cards")));
            out.extend((0..17).map(|k| lands[two[k % 2]]));
        }
        _ => {
            let all = if how == "pool" { pool_cards() } else { format_cards() };
            out.extend((0..24).map(|_| *all.choose(r).expect("cards")));
            out.extend((0..20).map(|k| lands[k % 5]));
        }
    }
    out
}

fn start(seed: u64) -> (Layer, ChaCha8Rng, String) {
    let mut r = ChaCha8Rng::seed_from_u64(seed ^ 0xDEED5);
    let how = var("DECKS").unwrap_or_else(|| ["human", "two", "any"][(seed % 3) as usize].into());
    let first = PlayerId((seed / 2 % 2) as u8);
    let decks = vec![deck(&mut r, &how), deck(&mut r, &how)];
    if var("BOARDS").is_none() {
        let config = GameConfig { decks, starting_life: 20, seed, logging: false, sideboards: Vec::new() };
        return (Layer::new(eng::start(cards().pool.clone(), &config, first)), r, how);
    }
    let (pool, lands) = (&cards().pool, basics());
    let permanent = |c: &CardRef| pool.get(*c).printed.as_ref().is_some_and(|p| !p.types.contains(CardType::Instant) && !p.types.contains(CardType::Sorcery) && !p.types.contains(CardType::Land) && !p.has_subtype(antikythera_core::card::Subtype::AURA));
    let players = decks.into_iter().map(|mut d| {
        rand::seq::SliceRandom::shuffle(&mut d[..], &mut r);
        let mut field: Vec<SetupPermanent> = (0..10).map(|k| SetupPermanent::new(lands[k % 5])).collect();
        let n = r.random_range(2..9);
        let (some, rest): (Vec<_>, Vec<_>) = d.into_iter().partition(|c| permanent(c));
        let (there, back) = some.split_at(n.min(some.len()));
        field.extend(there.iter().map(|c| SetupPermanent { tapped: r.random_bool(0.2), ..SetupPermanent::new(*c) }));
        let mut others: Vec<CardRef> = back.iter().copied().chain(rest).collect();
        rand::seq::SliceRandom::shuffle(&mut others[..], &mut r);
        let hand = others.split_off(others.len() - 7);
        let graveyard = others.split_off(others.len() - r.random_range(0..6));
        PlayerSetup { life: r.random_range(3..21), library: others, hand, graveyard, battlefield: field, ..PlayerSetup::default() }
    }).collect();
    let setup = Setup { players, turn_number: r.random_range(4..12), active_player: first, step: Step::PrecombatMain, seed, logging: false, opening_hand: false };
    (Layer::new(eng::start_from(cards().pool.clone(), &setup)), r, how)
}

/// Goes on by one answer of the layer's own at a time. `each`: before and after each.
fn go_on(l: &mut Layer, most: u32, mut each: impl FnMut(&Layer, &Layer)) -> Status {
    loop {
        let before = l.clone();
        let steps = l.counts.steps;
        let status = l.settle((steps + 1).min(most));
        if l.counts.steps > steps {
            each(&before, l);
        }
        if status != Status::TooLong || l.counts.steps >= most {
            return status;
        }
    }
}

fn play(seed: u64) -> Seen {
    let (mut l, mut r, how) = start(seed);
    let mut seen = Seen::default();
    let empty = Arc::new(Vec::new());
    let (mut owed, mut order): (Vec<Owed>, Order) = (Vec::new(), Order::default());
    // Some players use what they have, some pass a lot.
    let eager = [0.0, 0.5, 0.85][(seed / 3 % 3) as usize];
    let tell_all = var("GAME").is_some();
    let mut tell = var("GAME").map(|_| Vec::<String>::new());
    let settle_owed = |owed: &mut Vec<Owed>, l: &Layer, seen: &mut Seen| {
        if !owed.is_empty() && at_rest(l) {
            for o in owed.drain(..) {
                if !l.engine.current().is_over() && !(o.holds)(l) {
                    seen.fault(o.words, o.wherever);
                }
            }
        }
    };
    for n in 0u32.. {
        let (mut silent, mut late) = (Vec::new(), None);
        let status = go_on(&mut l, 20_000, |b, a| {
            match rightly_silent(b, a) {
                Ok(what) => seen.count(what),
                Err(e) if tell_all => {
                    println!("SILENT {e}: {:?} {:?} {:?}", decision(b), listed(b).0, b.engine.state().combat);
                    silent.push((e, String::new()));
                }
                Err(e) => silent.push((e, format!("game {seed}, question {n}, {}", asked_by(b)))),
            }
            settle_owed(&mut owed, a, &mut seen);
            if eng::unforeseen(&b.engine) != eng::unforeseen(&a.engine) {
                late = Some(format!("UNFORESEEN {:?} after {:?}, answered {:?}", eng::unforeseen(&a.engine), decision(b), a.engine.history().last()));
            }
        });
        if let (Some(x), Some(t)) = (late, &mut tell) {
            t.push(x);
        }
        silent.into_iter().for_each(|(e, w)| seen.fault(e, w));
        settle_owed(&mut owed, &l, &mut seen);
        match status {
            Status::Ask(seat) => assert_eq!(Some(seat), eng::seat(&l.engine)),
            Status::Over(_) => { seen.count("over"); break; }
            Status::TooLong => { seen.count("too long"); break; }
            Status::TooMany => { seen.count("too many"); break; }
        }
        if eng::shown(&l.engine).objects.len() > 600 {
            seen.count("too many");
            break;
        }
        let (w, d) = (l.waiting(), decision(&l));
        let (seat, by) = (d.player.0, asked_by(&l));
        let wherever = format!("game {seed} ({how}), question {n}, turn {}", l.engine.state().turn_number);
        seen.count("questions");
        seen.count(&format!("asked {w:?}"));
        if var("STEPS").is_some() {
            println!("AT {n}: {w:?} [{by}] {:?} {:?}", d.kind, l.options());
            let s = eng::shown(&l.engine);
            println!("AT    {:?} seat {seat}, stack {:?}, battlefield {:?}, graveyards {:?}", s.step, s.stack.iter().map(|o| (o, s.name_of(*o))).collect::<Vec<_>>(), s.battlefield.iter().map(|o| (s.objects[*o].controller.0, s.name_of(*o), l.id(s, *o).map(|i| i.0), s.objects[*o].tapped)).collect::<Vec<_>>(), s.players.iter().map(|p| p.graveyard.len()).collect::<Vec<_>>());
            for id in l.options().iter().flat_map(|o| o.act.named()) {
                println!("AT    {id:?} {:?}", l.object(s, id).map(|o| (o, s.objects[o].zone, s.battlefield.contains(&o))));
            }
        }
        let s = eng::shown(&l.engine);
        if l.options().iter().flat_map(|o| o.act.named()).any(|id| l.object(s, id).is_none()) {
            seen.fault(format!("an option names what is no more: {w:?}, {by}"), wherever.clone());
        }
        // The same in a dealt world.
        match l.deal(seat, seed ^ u64::from(n)) {
            Ok(world) => {
                if (world.waiting(), world.options()) != (w, l.options()) {
                    if tell.is_some() {
                        println!("DEAL {n}: {:?}\n    dealt: {:?} {:?}", l.options(), world.waiting(), world.options());
                    }
                    seen.fault(format!("a dealt world asks otherwise: {w:?}, {by}"), wherever.clone());
                }
                if n % 4 == 0 || matches!(w, Waiting::DeclareAttackers | Waiting::DeclareBlockers) {
                    let (ours, mut theirs) = (from_aky::view(&l, &empty), from_aky::view(&world, &empty));
                    theirs.opp_hand.clone_from(&ours.opp_hand); // What is dealt.
                    if let Some(x) = mtg_aky::support::diff(&ours, &theirs).first() {
                        seen.fault(format!("a dealt world looks otherwise: {w:?}, {by}: {}", x.chars().take(200).collect::<String>()), wherever.clone());
                    }
                }
            }
            Err(e) => seen.fault(format!("no world at {w:?}, {by}: {e}"), wherever.clone()),
        }
        if matches!(w, Waiting::DeclareAttackers | Waiting::DeclareBlockers) {
            if let Err(e) = declarations(&l, &mut r, &mut seen) {
                seen.fault(format!("{w:?}: {e}"), wherever.clone());
            }
            let asks = from_aky::declare(&l);
            let (mut attacks, mut blocks) = (Vec::new(), Vec::new());
            for (x, to) in &asks.asks {
                if r.random_bool(0.5) {
                    let to = *to.choose(&mut r).expect("something to attack or block");
                    if asks.blocking { blocks.push((*x, to.expect("an attacker"))) } else { attacks.push((*x, to)) }
                }
            }
            let (b, repaired) = (l.clone(), l.counts.repaired);
            let s = b.engine.state();
            let object = |id: Id| b.object(s, id).expect("a creature");
            let you = Target::Player(s.opponent(s.active_player));
            let legal = if asks.blocking {
                let set: Vec<_> = blocks.iter().map(|(x, y)| (object(*x), object(*y))).collect();
                eng::check_blockers(&b.engine, &set).is_ok() && eng::block_tax(s, &set) == 0
            } else {
                let set: Vec<_> = attacks.iter().map(|(x, y)| (object(*x), y.map_or(you, |y| Target::Object(object(y))))).collect();
                eng::check_attackers(&b.engine, &set).is_ok() && eng::attack_tax(s, &set) == 0
            };
            match l.declare(&attacks, &blocks) {
                Err(e) => {
                    seen.fault(format!("{w:?} refused: {e}"), wherever);
                    break;
                }
                Ok(mv) => {
                    if (l.counts.repaired == repaired) != legal {
                        seen.fault(format!("{w:?}: legal {legal}, repaired {}", l.counts.repaired - repaired), wherever.clone());
                    }
                    let s = eng::shown(&l.engine);
                    let there = s.combat.as_ref().map(|c| match &mv {
                        Move::Attack(set) => set.iter().all(|(x, t)| c.attacker(*x).is_some_and(|a| a.attacking == *t)) && c.attackers.len() == set.len(),
                        Move::Block(set) => set.iter().all(|(x, y)| c.attacker(*y).is_some_and(|a| a.blockers.contains(x))) && c.attackers.iter().map(|a| a.blockers.len()).sum::<usize>() == set.len(),
                        _ => false,
                    });
                    if there == Some(false) && !l.engine.mid_decision() && s.step == b.engine.state().step {
                        seen.fault(format!("{w:?}: something else is declared"), wherever);
                    }
                }
            }
            continue;
        }
        if let Err(e) = complete(&l) {
            seen.fault(format!("{w:?}, {by}: {e}"), wherever.clone());
        }
        let o = l.options();
        if o.len() < 2 || !matches!(w, Waiting::AssignCombatDamage | Waiting::AssignBlockerDamage) && o.windows(2).any(|x| x[0].act >= x[1].act) {
            seen.fault(format!("{w:?}, {by}: options out of order or too few"), wherever.clone());
            if let Some(t) = &mut tell {
                t.push(format!("ORDER {:?} {:?}", o, d.options));
            }
        }
        let pick = if w == Waiting::Priority && r.random_bool(eager) { r.random_range(1..o.len()) } else { r.random_range(0..o.len()) };
        let opt = o[pick].clone();
        if w == Waiting::OrderTriggers {
            order.see(&l);
        }
        if let Some(t) = &mut tell {
            let of = opt.act.primary().and_then(|x| at(&l, eng::shown(&l.engine), x)).map_or("", |x| &cards().pool.get(x.card).name);
            t.push(format!("{n}: seat {seat} {w:?} [{by}] {:?} {of} {:?}, of {}", opt.act, opt.mv, o.len()));
        }
        let before = l.clone();
        if let Err(e) = l.take(&opt.mv) {
            seen.fault(format!("{w:?}, {by}: refused: {e}"), wherever);
            break;
        }
        let of = match &opt.act {
            Act::Cast(id) | Act::PlayLand(id) | Act::Activate { source: id, .. } => before.object(eng::shown(&before.engine), *id).map_or(String::new(), |x| eng::shown(&before.engine).name_of(x).to_string()),
            _ => by,
        };
        let act = variant_of(&opt.act);
        if let (true, Some(t)) = (eng::unforeseen(&before.engine) != eng::unforeseen(&l.engine), &mut tell) {
            t.push(format!("UNFORESEEN {:?}", eng::unforeseen(&l.engine)));
        }
        let claim = match &opt.act {
            Act::OrderTriggers(list) => order.take(&before, list, &l).map(|()| None),
            _ => says(&before, &opt, w, &l),
        };
        match claim {
            Ok(None) => seen.count("true at once"),
            Ok(Some(holds)) => {
                seen.count("true later");
                owed.push(Owed { words: format!("{w:?} {act}, {of}: not so in the end"), wherever, holds });
            }
            Err(e) => seen.fault(format!("{w:?} {act}, {of}: {e}"), wherever),
        }
        settle_owed(&mut owed, &l, &mut seen);
    }
    let u = eng::unforeseen(&l.engine);
    if *u != Default::default() {
        seen.fault(format!("unforeseen: {:?}, {:?}", u.last, u.last_undone.map(|c| cards().pool.get(c).name.clone())), format!("game {seed} ({how})"));
    }
    for (k, n) in &l.counts.unknown {
        seen.unknown.insert(k.clone(), (*n, seed));
    }
    seen.count("games");
    if let Some(t) = tell {
        println!("{}", t.join("\n"));
    }
    seen
}

fn variant_of(a: &Act) -> String {
    let text = format!("{a:?}");
    text.split(['(', ' ', '{']).next().expect("a name").to_string()
}

fn known(words: &str) -> bool {
    KNOWN.iter().any(|k| words.contains(k.0) && words.contains(k.1))
}

#[test]
fn options_say_what_they_do_and_none_is_missing() {
    let (from, games) = var("GAME").map_or_else(|| (number("FROM", 0), number("GAMES", 300)), |g| (g.parse().expect("a number"), 1));
    let threads = number("RUST_TEST_THREADS", 2).min(games);
    let one = |seed| {
        std::panic::catch_unwind(|| play(seed)).unwrap_or_else(|e| {
            let mut s = Seen::default();
            s.fault(format!("panic: {}", mtg_aky::floor::panic_text(&*e)), format!("game {seed}"));
            s
        })
    };
    let next = std::sync::atomic::AtomicU64::new(from);
    let seen = std::thread::scope(|s| {
        let work = || {
            let mut all = Seen::default();
            loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= from + games {
                    return all;
                }
                all = all.and(one(seed));
            }
        };
        let runs: Vec<_> = (0..threads).map(|_| std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, work).expect("a thread")).collect();
        runs.into_iter().map(|r| r.join().expect("a thread")).fold(Seen::default(), Seen::and)
    });
    seen.counts.iter().for_each(|(k, n)| println!("{n:>9} {k}"));
    seen.unknown.iter().for_each(|(k, (n, g))| println!("UNKNOWN {n} {k} (game {g})"));
    let (named, new): (Vec<_>, Vec<_>) = seen.faults.iter().partition(|(k, _)| known(k));
    named.iter().for_each(|(k, (n, w))| println!("named {n} {k} ({w})"));
    new.iter().for_each(|(k, (n, w))| println!("FAULT {n} {k} ({w})"));
    assert!(new.is_empty() && seen.unknown.is_empty(), "{} faults, {} unknown questions", new.len(), seen.unknown.len());
}

/// The number of a mode is its place on the card. The layer finds it by the texts of the
/// engine's modes; here it is held against the bullets of the printed text, for every card
/// the engine has.
#[test]
fn modes_are_numbered_as_printed() {
    let pool = &cards().pool;
    let plain = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let (mut lists, mut wrong) = (0, Vec::new());
    for (_, def) in pool.iter() {
        let lines: Vec<String> = def.oracle_text.lines().map(plain).collect();
        // A line of its own ("+ {1} \u{2014} Destroy target artifact." for spree); else "tap or
        // untap target creature", where the words in between are missing.
        let place = |m: &str| lines.iter().position(|l| l.ends_with(m)).or_else(|| lines.iter().position(|l| l.contains(m)));
        let of = |a: &AbilityDef| match a {
            AbilityDef::Modal(m) => Some(m.clone()),
            a => if let [antikythera_core::card::Effect::Modes(m)] = a.effects() { Some(m.clone()) } else { None },
        };
        for modes in def.abilities.iter().filter_map(of) {
            lists += 1;
            let ours = printed(&modes);
            let places: Vec<Option<usize>> = ours.iter().map(|m| place(&plain(m))).collect();
            if MODES_READ.contains(&&def.name[..]) {
                continue;
            }
            if places.contains(&None) || places.windows(2).any(|w| w[0] >= w[1]) {
                wrong.push(format!("{}: {places:?} {ours:?}", def.name));
            }
        }
    }
    println!("{lists} lists of modes, {} not as printed", wrong.len());
    wrong.iter().for_each(|w| println!("  {w}"));
    assert!(lists > 500 && wrong.is_empty());
}
