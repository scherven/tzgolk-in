//! Boards of cards drawn at random from the format, in both engines, and the comparison
//! of the two readers there: for `boards.rs` and `games.rs`.
#![allow(dead_code, reason = "each of the two uses a part")]

use antikythera_core::card::{CardType, Subtype};
use antikythera_core::decision::{Choice, DecisionKind};
use engine::types::game_state::GameState;
use engine::types::identifiers::ObjectId;
use mtg_aky::act::Act;
use mtg_aky::cards::cards;
use mtg_aky::differences::agreed;
use mtg_aky::layer::{Layer, Numbers};
use mtg_aky::support::{diff, pair, placed, placed_there, Do, More, Position};
use mtg_aky::view::{Id, Obj, Types, View, Zone};
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky, from_phase};
use mtg_room::puzzle::{Card, Side};
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::walk;

/// The format's cards: lands, creatures, Auras, Equipment, other permanents, the rest.
pub struct Cards {
    pub creatures: Vec<String>,
    pub auras: Vec<String>,
    pub equipment: Vec<String>,
    pub others: Vec<String>,
    pub all: Vec<String>,
}

pub fn format() -> Cards {
    let pool = &cards().pool;
    let mut out = Cards { creatures: vec![], auras: vec![], equipment: vec![], others: vec![], all: vec![] };
    for n in &mtg_ai::ctx::ctx().vocab.names {
        let Some(c) = pool.lookup(n).and_then(|r| pool.get(r).printed.as_ref()) else { continue };
        let has = |t| c.types.contains(t);
        let to = if has(CardType::Creature) {
            &mut out.creatures
        } else if c.has_subtype(Subtype::AURA) {
            &mut out.auras
        } else if c.has_subtype(Subtype::EQUIPMENT) {
            &mut out.equipment
        } else if has(CardType::Artifact) || has(CardType::Enchantment) || has(CardType::Planeswalker) || has(CardType::Land) {
            &mut out.others
        } else {
            &mut out.all
        };
        to.push(n.clone());
    }
    let permanents = [&out.creatures, &out.auras, &out.equipment, &out.others].into_iter().flatten().cloned().collect::<Vec<_>>();
    out.all.extend(permanents);
    out
}

/// A board; each name is on the battlefield once, but for basics, so that moves in words
/// are clear.
pub fn board(cards: &Cards, seed: u64) -> Position {
    let r = &mut ChaCha8Rng::seed_from_u64(seed);
    let mut used: Vec<String> = Vec::new();
    let mut take = |from: &[String], n: usize, r: &mut ChaCha8Rng| -> Vec<String> {
        let mut out = Vec::new();
        for _ in 0..n {
            let c = from.choose(r).expect("cards").clone();
            if !used.contains(&c) {
                used.push(c.clone());
                out.push(c);
            }
        }
        out
    };
    let any = |n: usize, r: &mut ChaCha8Rng| (0..n).map(|_| cards.all.choose(r).expect("cards").clone()).collect::<Vec<_>>();
    let (mut sides, mut mores, mut fighters, mut things) = ([Side::default(), Side::default()], [More::default(), More::default()], Vec::new(), Vec::new());
    for k in 0..2 {
        let mut field: Vec<String> = (0..r.random_range(1..5)).map(|_| ["Plains", "Island", "Swamp", "Mountain", "Forest"].choose(r).expect("five").to_string()).collect();
        let n = r.random_range(1..7);
        let creatures = take(&cards.creatures, n, r);
        for c in &creatures {
            let toughness = card(c).toughness;
            if toughness < 1 {
                mores[k].counters.push((c.clone(), "+1/+1".into(), 3));
            } else if r.random_bool(0.2) {
                let (kind, n) = if toughness > 2 && r.random_bool(0.3) { ("-1/-1", 1) } else { ("+1/+1", r.random_range(1..4)) };
                mores[k].counters.push((c.clone(), kind.into(), n));
            }
        }
        fighters.extend(creatures.iter().cloned());
        field.extend(creatures);
        let n = r.random_range(0..3);
        field.extend(take(&cards.others, n, r));
        for (from, most) in [(&cards.auras, 2), (&cards.equipment, 2)] {
            let n = r.random_range(0..most);
            for c in take(from, n, r) {
                things.push((k, c.clone()));
                field.push(c);
            }
        }
        sides[k] = Side { battlefield: field.into_iter().map(|c| if r.random_bool(0.2) { Card::Full { name: c, tapped: true } } else { Card::Name(c) }).collect(), ..Side::default() };
        let (hand, grave, exile) = (r.random_range(0..4), r.random_range(0..4), r.random_range(0..3));
        (sides[k].hand, sides[k].graveyard, mores[k].exile) = (any(hand, r), any(grave, r), any(exile, r));
    }
    // What takes a creature's types or abilities away goes first and alone, on one without a
    // static ability: else the rest falls off, and phase lets such an ability work on
    // (CR 613.8, a fault of its layers). And not on one with -1/-1, which may die of it.
    // Progenitus has protection from everything.
    let mut taken: Vec<String> = mores.iter().flat_map(|m| &m.counters).filter(|c| c.1 == "-1/-1").map(|c| c.0.clone()).collect();
    things.sort_by_key(|t| !STRONG.contains(&t.1.as_str()));
    for (k, what) in things {
        let strong = STRONG.contains(&what.as_str());
        if strong && k == 0 {
            // Which came first, it or an anthem of seat 1, the two set-ups say differently.
            sides[k].battlefield.retain(|c| c.name() != what);
            continue;
        }
        let plain = |c: &&String| card(c).abilities.iter().map(|a| cards_table().ability(*a)).all(|a| !a.rule || a.rule_not_on_land);
        let free: Vec<&String> = fighters.iter().filter(|c| !taken.contains(c)).filter(|c| !strong || plain(c)).filter(|c| *c != "Progenitus").collect();
        // With no place it lies about: an Aura then can't be there.
        match free.choose(r) {
            Some(&to) => {
                if strong {
                    taken.push(to.clone());
                }
                mores[k].attached.push((what, to.clone()));
            }
            None => sides[k].battlefield.retain(|c| c.name() != what),
        }
    }
    let [me, opp] = sides;
    let mut p = Position::new(me, opp, Vec::new());
    (p.name, p.more) = (format!("board {seed}"), mores);
    p
}

/// Auras that make another thing of a creature.
const STRONG: [&str; 2] = ["Imprisoned in the Moon", "Witness Protection"];

pub fn cards_table() -> &'static mtg_aky::cards::Cards {
    mtg_aky::cards::cards()
}

pub fn card(n: &str) -> &'static antikythera_core::state::Characteristics {
    let pool = &cards().pool;
    pool.get(pool.lookup(n).expect("a card")).printed.as_ref().expect("printed")
}

/// A board in both engines.
pub struct Both {
    pub p: Position,
    pub there: GameState,
    pub here: Layer,
    /// Permanents tapped in only one of the two, over all views, and which they were.
    pub lands: u32,
    pub tapped: Vec<Id>,
    /// Mana in the pools, ours less phase's, at the last view.
    spare: i32,
    /// Cards that an effect gave flashback.
    pub given: Vec<Id>,
}

/// What was read at a question.
pub struct Seen {
    /// phase's view as it is, and as ours should be.
    pub theirs: View,
    pub wanted: View,
    pub ours: View,
}

/// Why a board is left before its end: not a fault, but counted.
pub enum Stop {
    /// The engines ask different things, or a move doesn't fit: which.
    Other(String),
    Wrong(Vec<String>),
}

impl Both {
    pub fn new(p: Position) -> Result<Both, String> {
        let there = p.phase_start()?;
        let mut here = Layer::new(p.engine(&cards().pool)?);
        here.number(Numbers::new(pair(&placed(&here.engine), &placed_there(&there))?)?);
        Ok(Both { p, there, here, lands: 0, tapped: Vec::new(), spare: 0, given: Vec::new() })
    }

    /// Both views; the options are phase's, so that no card only they name is missing.
    pub fn compare(&mut self, waiting: Option<Waiting>) -> Result<View, Stop> {
        self.see(waiting).map(|s| s.ours)
    }

    pub fn see(&mut self, waiting: Option<Waiting>) -> Result<Seen, Stop> {
        let seat = eng::seat(&self.here.engine).ok_or(Stop::Other("over".into()))?;
        let mut asked = from_phase::asked(&self.there, engine::types::player::PlayerId(seat), &self.p.names(seat)).map_err(|e| Stop::Other(format!("phase: {e}")))?;
        // A way to pay that no `Act` says, beside the plain one: not an option of ours.
        asked.candidates.retain(|c| from_phase::act(&self.there, &c.action).err().is_none_or(|e| !e.starts_with("payment_mode")));
        let mut theirs = from_phase::view(&asked).map_err(|e| Stop::Other(format!("phase: {e}")))?;
        if let Some(w) = waiting {
            // Before anybody was asked.
            (theirs.ask.waiting, theirs.options) = (w, Vec::new());
        }
        let (w, deck) = (theirs.ask.waiting, self.p.deck(seat));
        self.here.memory.before = None;
        let bare = from_aky::read(&self.here, w, Vec::new(), &deck);
        self.here.memory.before = theirs.ask.before.map(|id| walk::renumbered(&[Act::Cast(id)], &theirs, &bare).remove(0)).and_then(|a| a.primary());
        let options = walk::named_here(&agreed(&theirs, &theirs).0.options, &theirs, &bare, &self.there, &self.here).map_err(Stop::Other)?;
        let ours = from_aky::read(&self.here, w, options, &deck);
        if let (Some(a), Some(b)) = (&theirs.ask.split, &ours.ask.split) {
            // The walk asks at every attacker with two blockers, phase only where there is a choice.
            if a.source != b.source {
                return Err(Stop::Other("the damage of different attackers".into()));
            }
        }
        let mut wanted = agreed(&theirs, &ours).0;
        // The one named in `tests/tables.rs`.
        wanted.objs.iter_mut().filter(|o| o.name.text == "Quilled Greatwurm" && matches!(o.zone, Zone::Graveyard | Zone::Exile)).for_each(|o| o.usable_there = true);
        // phase's floor misses flashback that an effect gave (Sphinx of Forgotten Lore):
        // it isn't among the card's keywords there.
        let s = eng::shown(&self.here.engine);
        // Once it is cast that way and exiled phase's card has the keyword for good, to no use.
        let now: Vec<Id> = s.granted_flashback.iter().filter(|&&id| {
            s.objects.get(id).is_some() || s.lki.get(&id).and_then(|l| l.moved_to).and_then(|to| s.objects.get(to)).is_some_and(|o| o.zone == antikythera_core::state::Zone::Stack)
        }).filter_map(|&id| self.here.id(s, id)).collect();
        self.given.extend(s.granted_flashback.iter().filter_map(|&id| self.here.id(s, id)));
        for o in wanted.objs.iter_mut().filter(|o| self.given.contains(&o.id)) {
            // With flashback printed on it as well there is nothing to say.
            if !cards().pool.lookup(o.name.text).is_some_and(|c| cards().card(c).usable_there) {
                o.usable_there = o.zone == Zone::Graveyard && now.contains(&o.id);
            }
        }
        // Which of several sources of mana a cost taps is the engine's matter. Counted, and as
        // many must be tapped, unless one that makes several mana is among them (Bloom
        // Tender with a land to spare), what one of them had left over was spent, or a
        // Treasure went in place of a land.
        let source = |o: &Obj, here: Id| {
            let id = self.here.object(s, here).filter(|_| o.zone == Zone::Battlefield);
            // One that was a land for a while (Imprisoned in the Moon) stays tapped after.
            self.tapped.contains(&o.id) || id.and_then(|id| s.characteristics(id)).is_some_and(|c| o.types.has(Types::LAND) || c.abilities.iter().any(|a| cards().ability(*a).mana))
        };
        let treasures = |v: &View| v.objs.iter().filter(|o| o.name.text == "Treasure" && o.zone == Zone::Battlefield).count();
        if treasures(&wanted) != treasures(&ours) {
            return Err(Stop::Other("a Treasure spent in one of them".into()));
        }
        // What it made may be spent after it has died, or has come back untapped.
        let back = ours.objs.iter().any(|o| o.name.text == "Valkyrie's Call" && o.zone == Zone::Battlefield);
        let many = wanted.objs.iter().chain(&ours.objs).any(|o| (o.tapped || back || o.zone == Zone::Graveyard) && matches!(o.name.text, "Bloom Tender" | "Elvish Archdruid"));
        let (mut other, mut which, mut seen) = (0i32, Vec::new(), Vec::new());
        // A token has another number here, but the same place.
        let same = wanted.objs.len() == ours.objs.len();
        for (k, o) in wanted.objs.iter_mut().enumerate() {
            let q = if same { ours.objs.get(k).filter(|q| q.name == o.name) } else { ours.obj(o.id) };
            if let Some(q) = q.filter(|q| q.tapped != o.tapped && q.zone == Zone::Battlefield && source(o, q.id)) {
                other += if q.tapped { 1 } else { -1 };
                which.push(format!("{} {}", if q.tapped { "here" } else { "there" }, o.name.text));
                self.lands += 1;
                seen.push(o.id);
                o.tapped = q.tapped;
            }
        }
        self.tapped.extend(seen.iter().copied());
        let pool = s.players.iter().map(|p| p.mana_pool.total() as i32).sum::<i32>() - self.there.players.iter().map(|p| p.mana_pool.total() as i32).sum::<i32>();
        let before = std::mem::replace(&mut self.spare, pool);
        if std::env::var("GAME").is_ok() && (before, pool) != (0, 0) {
            println!("     mana left over, ours less phase's: {before}, now {pool}; tapped here more: {other} ({})", which.join(", "));
        }
        let many = many || other == pool - before;
        if !seen.is_empty() && (other == 0 || many) {
            // phase goes on with ours, and is read again: a land may be a creature too.
            // By number: the cards of a library are in one list only.
            for b in wanted.objs.iter().filter(|b| theirs.obj(b.id).is_some_and(|a| a.tapped != b.tapped)) {
                self.there.objects.get_mut(&ObjectId(b.id.0.into())).expect("a card of phase's").tapped = b.tapped;
            }
            // Who can attack or block was listed as the question came up.
            engine::game::combat::refresh_combat_declaration_waiting_for(&mut self.there);
            return self.see(waiting);
        }
        let mut wrong: Vec<String> = ours.faults().into_iter().map(|f| format!("our view: {f}")).collect();
        if other != 0 && !many {
            wrong.push(format!("{other} more permanents tapped here: {}", which.join(", ")));
        }
        wrong.extend(diff(&wanted, &ours));
        if wrong.is_empty() {
            return Ok(Seen { theirs, wanted, ours });
        }
        // A library shuffled and drawn from before anybody was asked: each engine by its own
        // chance. The hands of the *games* are compared, not what was read of them.
        let own = |l: &[antikythera_core::ids::ObjId]| ascending(l.iter().filter_map(|&o| self.here.id(s, o)).map(|i| i.0));
        for (p, q) in self.there.players.iter().zip(&s.players) {
            let (hand, library) = (ascending(p.hand.iter().map(|o| o.0 as u32)), ascending(p.library.iter().map(|o| o.0 as u32)));
            if hand.len() == q.hand.len() && library.len() == q.library.len() && (hand != own(&q.hand) || library != own(&q.library)) {
                return Err(Stop::Other("other cards taken from a library just shuffled".into()));
            }
            if library.len() != q.library.len() && q.library.iter().chain(&q.graveyard).any(|&o| s.name_of(o) == "Progenitus") {
                return Err(Stop::Other("rules: Progenitus milled by Sphinx's Tutelage: phase counts it, and goes on".into()));
            }
            // Sphinx's Tutelage goes on while the two cards have a color in common, Consuming
            // Aberration until there is a land.
            let grave = |l: &mut dyn Iterator<Item = u32>| ascending(l);
            let all = (grave(&mut p.library.iter().chain(&p.graveyard).map(|o| o.0 as u32)), grave(&mut own(&q.library).into_iter().chain(own(&q.graveyard))));
            if library.len() != q.library.len() && all.0 == all.1 && s.battlefield.iter().any(|&o| matches!(s.name_of(o), "Sphinx's Tutelage" | "Consuming Aberration")) {
                return Err(Stop::Other("other cards milled from a library just shuffled".into()));
            }
        }
        if let Some(why) = known(&wrong, &wanted, &ours) {
            return Err(Stop::Other(format!("rules: {why}")));
        }
        if std::env::var("GAME").is_ok() {
            // Whole, for whoever looks into one.
            println!("phase {}\nhere  {}", serde_json::to_string(&wanted).expect("JSON"), serde_json::to_string(&ours).expect("JSON"));
        }
        Err(Stop::Wrong(wrong))
    }

    pub fn play(&mut self, m: &Do) -> Result<(), Stop> {
        let there = Position::phase_play(&mut self.there, m).and_then(|_| Position::phase_settle(&mut self.there));
        let here = walk::play(&mut self.here.engine, m).and_then(|_| walk::settle(&mut self.here.engine));
        if there.is_err() || here.is_err() {
            self.meet()?;
        }
        Self::both(there, here)
    }

    /// The same without looking where a move doesn't fit.
    pub fn play_on(&mut self, m: &Do) -> Result<(), Stop> {
        let there = Position::phase_play(&mut self.there, m).and_then(|_| Position::phase_settle(&mut self.there));
        Self::both(there, walk::play(&mut self.here.engine, m).and_then(|_| walk::settle(&mut self.here.engine)))
    }

    pub fn both(there: Result<(), String>, here: Result<(), String>) -> Result<(), Stop> {
        // Where neither can go on, it is for the same reason.
        let short = |e: String| e.split(|c: char| !c.is_alphabetic() && c != ' ').next().expect("a first").to_string();
        match (there, here) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(e), Err(f)) => Err(Stop::Other(format!("no such move in either: {} | {}", short(e), short(f)))),
            (Err(e), Ok(())) => Err(Stop::Other(format!("not on phase: {}", short(e)))),
            (Ok(()), Err(e)) => Err(Stop::Other(format!("not here: {}", short(e)))),
        }
    }

    /// Neither went where it should: at the same other question the views are compared
    /// all the same.
    pub fn meet(&mut self) -> Result<(), Stop> {
        if !self.together() {
            return Ok(());
        }
        let kind = walk::kind(walk::open(&self.here.engine).map_err(Stop::Other)?);
        self.compare(None)?;
        Err(Stop::Other(format!("equal at {kind}")))
    }

    /// Both ask the same seat the same, in the same step.
    pub fn together(&self) -> bool {
        let Ok(d) = walk::open(&self.here.engine) else { return false };
        use Waiting::*;
        let same = match walk::kind(d).as_str() {
            "PriorityAction" => &[Priority] as &[Waiting],
            "ChooseTarget" => &[TriggerTargetSelection, TargetSelection],
            "ChooseMode" => &[AbilityModeChoice, ModeChoice],
            "YouMay" => &[OptionalEffectChoice],
            "OrderTriggers" => &[OrderTriggers],
            "DeclareAttackers" => &[DeclareAttackers],
            "DeclareBlockers" => &[DeclareBlockers],
            "Scry" => &[ScryChoice],
            "ChooseReplacement" => &[ReplacementChoice],
            "ChooseCopy" => &[CopyTargetChoice],
            "ChooseOption" => &[ChooseOneOfBranch, UnlessPaymentChooseCost],
            "AssignCombatDamage" => &[AssignCombatDamage],
            "Surveil" => &[SurveilChoice],
            "Discard" => &[DiscardToHandSize, DiscardChoice, RevealChoice, WardDiscardChoice],
            "LegendRule" => &[ChooseLegend],
            "Kicker" | "ChooseAdditionalCost" => &[OptionalCostChoice],
            "ChooseDiscardCost" | "ChooseSacrifice" => &[PayCost],
            "ChooseX" => &[ChooseXValue],
            "SearchLibrary" => &[SearchChoice, DigChoice],
            "TopOrBottom" => &[TopOrBottomChoice],
            "PayOrCounter" => &[UnlessPayment],
            "ChooseCard" => &[EffectZoneChoice, ChooseFromZoneChoice, DigChoice],
            "Edict" => &[EffectZoneChoice],
            "ChooseColor" | "ChooseType" => &[NamedChoice],
            "CastFromExile" => &[CastOffer],
            _ => &[],
        };
        let owner = phase_ai::auto_play::eligible_ai_decision(&self.there, &[0, 1].map(engine::types::player::PlayerId).into()).map(|d| d.1 .0);
        let s = eng::shown(&self.here.engine);
        // Triggers to be put in order: the same ones, and not after something has resolved in
        // one of the two (a spell on top of the stack here that isn't there).
        if let (engine::types::game_state::WaitingFor::OrderTriggers { triggers, .. }, "OrderTriggers") = (&self.there.waiting_for, walk::kind(d).as_str()) {
            let mut there: Vec<&str> = triggers.iter().map(|t| t.source_name.as_str()).collect();
            let mut here: Vec<&str> = d.options.iter().filter_map(|c| if let Choice::Trigger(i) = c { Some(s.name_of_or_lki(s.pending_triggers.get(*i)?.ability.source)) } else { None }).collect();
            (there.sort_unstable(), here.sort_unstable());
            let spells = |n: usize| s.stack.len() > n && s.objects[s.stack[s.stack.len() - 1]].ability.is_none();
            if there != here || spells(self.there.stack.len()) {
                return false;
            }
        }
        // Asked by the same card, where a resolution asks: ours also asks whether to discard with
        // nothing in hand, and the two may be at different things of one kind.
        let named = mtg_room::game::short_debug(&self.there.waiting_for);
        let source = named.split_once("source_id: ObjectId(").and_then(|(_, r)| r.split(')').next()?.parse().ok()).and_then(|n| self.there.objects.get(&ObjectId(n)));
        let top = eng::resolving(&self.here.engine).map(|top| s.name_of_or_lki(s.objects[top].ability.as_ref().map_or(top, |a| a.source)));
        if source.zip(top).is_some_and(|(a, b)| a.name != b) {
            return false;
        }
        self.there.turn_number == s.turn_number && format!("{:?}", self.there.phase) == format!("{:?}", from_aky::step(s.step)) && eng::seat(&self.here.engine) == owner && self.asked().is_some_and(|w| same.contains(&w))
    }

    /// Spells and abilities lie alike on both stacks.
    pub fn stacked(&self) -> bool {
        let s = eng::shown(&self.here.engine);
        let there = self.there.stack.iter().map(|e| matches!(e.kind, engine::types::game_state::StackEntryKind::Spell { .. }));
        // What resolves has left phase's.
        let top = eng::resolving(&self.here.engine);
        if !there.eq(s.stack.iter().filter(|&&o| Some(o) != top).map(|&o| s.objects[o].ability.is_none())) {
            return false;
        }
        // Of as many abilities another may be on top: phase gives priority to who chose a
        // trigger's target, not to the active player, and so has gone on by one.
        self.there.stack.iter().zip(s.stack.iter().filter(|&&o| Some(o) != top)).all(|(e, &o)| {
            let Some(a) = &s.objects[o].ability else { return true };
            let (there, here) = (self.there.objects.get(&e.source_id).map(|o| o.name.as_str()), s.name_of_or_lki(a.source));
            there.is_none_or(|n| n == here || here == "?" || n == "Legitimate Businessperson")
        })
    }

    /// The engine deals the hidden cards anew: the view stays as it is. Whether the other
    /// hand is another one.
    pub fn hides(&self, seen: &View, seed: u64) -> Result<bool, String> {
        let mut world = self.here.clone();
        world.engine = self.here.engine.deal(antikythera_core::ids::PlayerId(seen.me), seed).map_err(|e| format!("{e:?}"))?;
        let again = from_aky::read(&world, seen.ask.waiting, seen.options.clone(), &self.p.deck(seen.me));
        let other = again.opp_hand != seen.opp_hand;
        let again = View { opp_hand: seen.opp_hand.clone(), ..again };
        if again == *seen { Ok(other) } else { Err(format!("{:?}", diff(seen, &again))) }
    }

    /// Where the views differ because the games do: what is known of it.
    pub fn rules(&self, last: &str) -> Option<&'static str> {
        let s = eng::shown(&self.here.engine);
        let on = |n: &str| s.battlefield.iter().any(|&o| s.name_of(o) == n);
        if on("Akroma's Memorial") && on("Embercleave") {
            // CR 702.16d: protection from red makes it fall off. On phase its bonus stays.
            return Some("rules: Embercleave on a creature with protection from red");
        }
        if on("Authority of the Consuls") && last.contains("Rise of the Dark Realms") {
            // Creatures of another's graveyard: phase brings them in untapped.
            return Some("rules: Authority of the Consuls, creatures from its player's own graveyard");
        }
        if self.p.sides.iter().any(|p| p.library.iter().any(|n| n == "Progenitus")) {
            // Milled one at a time here, so shuffled in between (rules-gaps.md: accepted).
            return Some("rules: Progenitus milled");
        }
        None
    }

    /// Each engine shuffles its own way: the same cards in another order are put in ours.
    pub fn shuffled(&mut self) -> bool {
        let s = eng::shown(&self.here.engine);
        let mut any = false;
        for (k, p) in s.players.iter().enumerate() {
            // The top is last here, first there.
            let ours: Vec<ObjectId> = p.library.iter().rev().filter_map(|&o| self.here.id(s, o)).map(|id| ObjectId(u64::from(id.0))).collect();
            let theirs: Vec<ObjectId> = self.there.players[k].library.iter().copied().collect();
            let sorted = |v: &[ObjectId]| { let mut v = v.to_vec(); v.sort(); v };
            if ours != theirs && sorted(&ours) == sorted(&theirs) {
                self.there.players[k].library = ours.into_iter().collect();
                any = true;
            }
        }
        any
    }

    pub fn asked(&self) -> Option<Waiting> {
        Waiting::of(&mtg_room::game::short_debug(&self.there.waiting_for).chars().take_while(|c| c.is_alphanumeric()).collect::<String>())
    }

    /// Both ask for this.
    pub fn asks(&mut self, w: Waiting, kind: DecisionKind) -> Result<(), Stop> {
        let there = self.asked();
        let here = walk::open(&self.here.engine).map_err(Stop::Other)?.kind.clone();
        if there != Some(w) || here != kind {
            self.meet()?;
        }
        let steps = (format!("{:?}", self.there.phase), format!("{:?}", from_aky::step(eng::shown(&self.here.engine).step)));
        if steps.0 != steps.1 {
            if std::env::var("BOARD").is_ok() {
                println!("phase: {:?}\nhere: {:?}", self.there.waiting_for, walk::open(&self.here.engine));
            }
            return Err(Stop::Other(format!("{w:?}: phase is in {}, we in {}", steps.0, steps.1)));
        }
        if there == Some(w) && here == kind { Ok(()) } else { Err(Stop::Other(format!("{w:?}: {there:?} on phase, {} here", walk::kind(walk::open(&self.here.engine).expect("open"))))) }
    }

    pub fn name(&self, id: Id) -> String {
        let s = eng::shown(&self.here.engine);
        s.name_of(self.here.object(s, id).expect("a card")).to_string()
    }
}

fn ascending(ids: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut v: Vec<u32> = ids.collect();
    v.sort_unstable();
    v
}

/// Differences of the engines' rules, each looked up in the cards' texts and rules, not of
/// the readers: which one of these it is, if it can be told from the two views. `wrong`
/// must say no more than what the case explains.
fn known(wrong: &[String], theirs: &View, ours: &View) -> Option<&'static str> {
    let has = |v: &View, n: &str| v.objs.iter().any(|o| o.name.text == n && o.zone == Zone::Battlefield);
    let count = |v: &View, n: &str| v.objs.iter().filter(|o| o.name.text == n && o.zone == Zone::Battlefield).count();
    let cards = |v: &View| v.objs.len();
    let only = |f: &dyn Fn(&str) -> bool| wrong.iter().all(|w| f(w));
    if has(ours, "Authority of the Consuls") && only(&|w| w.contains(").tapped: true | false") || w.contains("more permanents tapped here")) {
        return Some("Authority of the Consuls: phase taps what the opponent has enter under my control");
    }
    if has(ours, "Authority of the Consuls") && only(&|w| w.contains(").tapped: false | true") || w.contains("more permanents tapped here")) {
        return Some("Authority of the Consuls: phase lets creatures from its player's own graveyard enter untapped");
    }
    // As many of each name are tapped.
    let tapped = |v: &View| {
        let mut l: Vec<_> = v.objs.iter().filter(|o| o.tapped).map(|o| (o.name.text, o.controller)).collect();
        l.sort_unstable();
        l
    };
    if only(&|w| w.contains(").tapped: ")) && tapped(theirs) == tapped(ours) {
        return Some("no rule: which of several of one name was tapped as a cost");
    }
    if has(ours, "Legitimate Businessperson") && only(&|w| w.contains("(Legitimate Businessperson).rule: false | true")) {
        return Some("Witness Protection: phase forgets \"can't block this turn\" when the next static ability comes");
    }
    if has(ours, "Giada, Font of Hope") && count(ours, "Giada, Font of Hope") > 1 && only(&|w| [".counters", ".power", ".toughness"].iter().any(|x| w.contains(&format!("(Giada, Font of Hope){x}")))) {
        return Some("Giada, Font of Hope: two tokens of it at once, how many counters each");
    }
    if ours.objs.iter().any(|o| o.name.text == "Arcane Epiphany" && o.zone == Zone::Stack && o.owner != o.controller) && only(&|w| w.contains("more permanents tapped here")) {
        return Some("Arcane Epiphany cast by another than its owner: phase asks whether the owner has a Wizard");
    }
    if only(&|w| w.contains("more permanents tapped here")) && ours.objs.iter().any(|o| o.name.text == "Soulstone Sanctuary" && o.zone == Zone::Graveyard) {
        return Some("no rule: a land tapped for mana in one of the two has died");
    }
    if only(&|w| w.contains("1 more permanents tapped here")) && ours.objs.iter().any(|o| o.name.text == "Faebloom Trick" && o.zone != Zone::Battlefield) && ours.objs.iter().any(|o| o.name.text == "Soulstone Sanctuary" && o.zone == Zone::Battlefield && o.tapped) {
        return Some("no rule: a land tapped for mana in one of the two has been tapped by Faebloom Trick in the other");
    }
    if has(ours, "Cat Collector") && count(theirs, "Cat") > count(ours, "Cat") {
        return Some("Cat Collector: phase counts from its own arrival whether life was gained for the first time this turn");
    }
    for n in ["Dreadwing Scavenger", "Billowing Shriekmass"] {
        let six = ours.objs.iter().any(|o| o.name.text == n && o.zone == Zone::Battlefield && ours.players[usize::from(o.controller)].graveyard < 7);
        if six && only(&|w| w.contains(&format!("]({n}).")) || w.contains(".order[") || w.contains(".declare.")) {
            return Some("threshold: phase counts a token on its way through the graveyard as the seventh card, and goes on doing so");
        }
    }
    // Elenda gets +1/+1 while her player has more life than at the start.
    let elenda = |o: &Obj| o.name.text == "Legitimate Businessperson" && ours.players[usize::from(o.controller)].life > 20 && theirs.obj(o.id).is_some_and(|t| (t.power, t.toughness) == (o.power + 1, o.toughness + 1));
    if ours.objs.iter().any(elenda) && only(&|w| w.contains("(Legitimate Businessperson).") || w.contains(".order")) {
        return Some("Witness Protection: phase goes on giving Elenda, Saint of Dusk what her player's life gave her");
    }
    if has(ours, "Slumbering Cerberus") && only(&|w| w.contains("(Slumbering Cerberus).counters: ")) {
        return Some("Slumbering Cerberus: phase takes a stun counter off as it untaps, though it isn't tapped");
    }
    let moon = |o: &Obj| matches!(o.name.text, "Gnarlid Colony" | "Inspiring Paladin") && o.zone == Zone::Battlefield && !o.is(Types::CREATURE);
    if has(ours, "Imprisoned in the Moon") && ours.objs.iter().any(moon) && only(&|w| w.contains(").keys")) {
        return Some("Imprisoned in the Moon: phase goes on giving what Gnarlid Colony or Inspiring Paladin gave");
    }
    // What puts a counter on itself whenever its player gains life.
    let grows = |w: &str| ["Fiendish Panda", "Ajani's Pridemate", "Exemplar of Light"].iter().any(|n| ["counters", "power", "toughness"].iter().any(|x| w.contains(&format!("({n}).{x}: "))));
    if has(ours, "Bloodthirsty Conqueror") && only(&|w| w.contains("].life: ") || grows(w) || w.contains(".order[")) {
        return Some("Bloodthirsty Conqueror: phase triggers once for each creature that deals damage");
    }
    let moon = |o: &Obj| o.name.text == "Dreadwing Scavenger" && o.zone == Zone::Battlefield && !o.is(Types::CREATURE);
    if has(ours, "Imprisoned in the Moon") && ours.objs.iter().any(moon) && only(&|w| w.contains("(Dreadwing Scavenger).")) {
        return Some("Imprisoned in the Moon: phase leaves Dreadwing Scavenger what threshold gives it");
    }
    if has(ours, "Goblin Boarders") && ours.objs.iter().any(|o| o.name.text == "Rise of the Dark Realms" && o.zone == Zone::Graveyard) && only(&|w| w.contains("(Goblin Boarders).") || w.contains(".order[")) {
        return Some("Goblin Boarders: phase forgets raid when it comes from the opponent's graveyard");
    }
    let of = |card: &str, kind: &str| cards_table().pool.lookup(card).is_some_and(|c| cards_table().pool.get(c).subtypes.iter().any(|s| s == kind));
    let angel = |w: &str| ours.objs.iter().any(|o| [".counters: 0 | ", ".power", ".toughness"].iter().any(|x| w.contains(&format!("({}){x}", o.name.text))) && of(o.name.text, "Angel"));
    if has(ours, "Giada, Font of Hope") && ours.objs.iter().any(|o| o.name.text == "Rise of the Dark Realms" && o.zone == Zone::Graveyard) && only(&|w| angel(w) || w.contains(".order[")) {
        return Some("Giada, Font of Hope: phase gives no counter to an Angel from the opponent's graveyard");
    }
    let stolen = |w: &str| w.contains("(Nine-Lives Familiar).controller: ") || w.contains("(Nine-Lives Familiar).sick: ") || w.contains(".order[");
    if only(&stolen) {
        return Some("Nine-Lives Familiar: phase gives it back to its owner, not to who controlled it as it died");
    }
    // Asked for in engine-requests.md; each to go when it is there.
    if has(ours, "Fishing Pole") && count(ours, "Fish") > count(theirs, "Fish") && cards(ours) - cards(theirs) == count(ours, "Fish") - count(theirs, "Fish") {
        return Some("Fishing Pole: ours makes a Fish without a bait counter to remove");
    }
    if ours.ask.waiting == Waiting::ReplacementChoice && only(&|w| w.contains(").damage: 0 | ")) {
        return Some("a fight: ours asks how to prevent one's damage when the other's is dealt already");
    }
    if count(ours, "Abyssal Harvester") == count(theirs, "Abyssal Harvester") + 1 && cards(ours) == cards(theirs) + 1 {
        return Some("Abyssal Harvester: a token of itself that made another stays, ours takes only the rest for other Nightmares");
    }
    // And here only what an Electroduplicate made a copy of: it is no Nightmare.
    if has(ours, "Abyssal Harvester") && ours.objs.iter().any(|o| o.name.text == "Electroduplicate" && matches!(o.zone, Zone::Graveyard | Zone::Exile)) && cards(ours) == cards(theirs) + 1 && ours.objs.iter().filter(|o| o.token).count() == theirs.objs.iter().filter(|o| o.token).count() + 1 {
        return Some("Electroduplicate: ours makes the copy of a Nightmare no Nightmare, and Abyssal Harvester leaves it");
    }
    // Several of one name, each its own cost.
    if count(ours, "Fishing Pole") > 1 && only(&|w| w.contains("(Fishing Pole).tapped: ") || w.contains("(Fishing Pole).counters: ")) {
        return Some("no rule: which of several Fishing Poles was tapped, and has the counter");
    }
    // State-based actions happen at once, so either order of asking and burying will do.
    let doomed = |o: &Obj| o.is(Types::CREATURE) && o.toughness <= o.damage as i32 || count(ours, o.name.text) > 1;
    // A token has another number here.
    let gone = |o: &&Obj| !o.token && o.zone == Zone::Battlefield && theirs.obj(o.id).is_none_or(|t| t.zone != Zone::Battlefield);
    if ours.ask.waiting == Waiting::ChooseLegend && ours.objs.iter().any(|o| gone(&o)) && ours.objs.iter().filter(gone).all(doomed) && only(&|w| [".objs: ", ".order[", "].graveyard: "].iter().any(|x| w.contains(x))) {
        return Some("a legend rule: phase has buried what dies with it, or lost to another such choice, before it asks");
    }
    if has(ours, "Legitimate Businessperson") && only(&|w| w.contains(").keys")) {
        return Some("Witness Protection: phase goes on giving what Gnarlid Colony gave, ours leaves Skyknight Squire the flying it gives itself");
    }
    if only(&grows) {
        return Some("lifelink over several creatures: phase gains life once for each, and triggers as often");
    }
    if count(theirs, "Soulstone Sanctuary") == count(ours, "Soulstone Sanctuary") + 1 && count(ours, "Legitimate Businessperson") == count(theirs, "Legitimate Businessperson") + 1 {
        return Some("Witness Protection on a land that is a creature this turn: it stays what it was on phase");
    }
    let cleave = |w: &str| [").keys", ").power", ").toughness", ".order", ".declare"].iter().any(|x| w.contains(x));
    if has(ours, "Embercleave") && has(ours, "Akroma's Memorial") && only(&cleave) {
        return Some("Embercleave: phase goes on counting its +1/+1 and double strike after protection from red took it off");
    }
    None
}
