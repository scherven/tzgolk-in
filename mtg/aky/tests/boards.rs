//! Crowded boards of cards drawn at random from the format, set up in both engines
//! and read by both readers: at the main phase, at the attack, at the block and
//! after it. `positions.json` has a position for each kind of question; here cards act
//! on each other (what anthems, Auras, Equipment, counters and "can't block" make of
//! a creature, and whom it may attack or block).
//!
//! Needs MTG_FORMAT and the card data (README). BOARDS: how many (300), BOARD: this
//! one alone, in words; LIST: which boards stopped with this text.
//! `cargo test --release -p mtg-aky -j 4 --test boards -- --include-ignored --nocapture`.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use antikythera_core::card::{CardType, Subtype};
use antikythera_core::decision::DecisionKind;
use engine::types::game_state::GameState;
use mtg_aky::cards::cards;
use mtg_aky::differences::agreed;
use mtg_aky::layer::{Layer, Numbers};
use mtg_aky::support::{diff, pair, placed, placed_there, Do, More, Position};
use mtg_aky::view::{Id, View, Zone};
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky, from_phase};
use mtg_room::puzzle::{Card, Side};
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

mod walk;

/// The format's cards: lands, creatures, Auras, Equipment, other permanents, the rest.
struct Cards {
    creatures: Vec<String>,
    auras: Vec<String>,
    equipment: Vec<String>,
    others: Vec<String>,
    all: Vec<String>,
}

fn format() -> Cards {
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
fn board(cards: &Cards, seed: u64) -> Position {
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

fn cards_table() -> &'static mtg_aky::cards::Cards {
    mtg_aky::cards::cards()
}

fn card(n: &str) -> &'static antikythera_core::state::Characteristics {
    let pool = &cards().pool;
    pool.get(pool.lookup(n).expect("a card")).printed.as_ref().expect("printed")
}

/// A board in both engines.
struct Both {
    p: Position,
    there: GameState,
    here: Layer,
}

/// Why a board is left before its end: not a fault, but counted.
enum Stop {
    /// The engines ask different things, or a move doesn't fit: which.
    Other(String),
    Wrong(Vec<String>),
}

impl Both {
    fn new(p: Position) -> Result<Both, String> {
        let there = p.phase_start()?;
        let mut here = Layer::new(p.engine(&cards().pool)?);
        here.number(Numbers::new(pair(&placed(&here.engine), &placed_there(&there))?)?);
        Ok(Both { p, there, here })
    }

    /// Both views; the options are phase's, so that no card only they name is missing.
    fn compare(&mut self, waiting: Option<Waiting>) -> Result<View, Stop> {
        let seat = eng::seat(&self.here.engine).ok_or(Stop::Other("over".into()))?;
        let mut theirs = from_phase::position(&self.there, engine::types::player::PlayerId(seat), &self.p.names(seat)).map_err(|e| Stop::Other(format!("phase: {e}")))?;
        if let Some(w) = waiting {
            // Before anybody was asked.
            (theirs.ask.waiting, theirs.options) = (w, Vec::new());
        }
        self.here.memory.before = theirs.ask.before;
        let (w, deck) = (theirs.ask.waiting, self.p.deck(seat));
        let bare = from_aky::read(&self.here, w, Vec::new(), &deck);
        let ours = from_aky::read(&self.here, w, walk::renumbered(&agreed(&theirs, &theirs).0.options, &theirs, &bare), &deck);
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
        let given: Vec<Id> = s.granted_flashback.iter().filter_map(|&id| self.here.id(s, id)).collect();
        wanted.objs.iter_mut().filter(|o| given.contains(&o.id)).for_each(|o| o.usable_there = true);
        let mut wrong: Vec<String> = ours.faults().into_iter().map(|f| format!("our view: {f}")).collect();
        wrong.extend(diff(&wanted, &ours));
        if wrong.is_empty() { Ok(ours) } else { Err(Stop::Wrong(wrong)) }
    }

    fn play(&mut self, m: &Do) -> Result<(), Stop> {
        let there = Position::phase_play(&mut self.there, m).and_then(|_| Position::phase_settle(&mut self.there));
        let here = walk::play(&mut self.here.engine, m).and_then(|_| walk::settle(&mut self.here.engine));
        if there.is_err() || here.is_err() {
            self.meet()?;
        }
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
    fn meet(&mut self) -> Result<(), Stop> {
        let Ok(d) = walk::open(&self.here.engine) else { return Ok(()) };
        let (kind, there) = (walk::kind(d), self.asked());
        let steps = format!("{:?}", self.there.phase) == format!("{:?}", from_aky::step(eng::shown(&self.here.engine).step));
        use Waiting::*;
        let same = match kind.as_str() {
            "PriorityAction" => &[Priority] as &[Waiting],
            "ChooseTarget" => &[TriggerTargetSelection],
            "ChooseMode" => &[AbilityModeChoice],
            "YouMay" => &[OptionalEffectChoice],
            "OrderTriggers" => &[OrderTriggers],
            "AssignCombatDamage" => &[AssignCombatDamage],
            "Surveil" => &[SurveilChoice],
            "Discard" => &[DiscardToHandSize, DiscardChoice],
            "LegendRule" => &[ChooseLegend],
            _ => &[],
        };
        let seat = eng::seat(&self.here.engine);
        let owner = phase_ai::auto_play::eligible_ai_decision(&self.there, &[0, 1].map(engine::types::player::PlayerId).into()).map(|d| d.1 .0);
        if !steps || seat != owner || there.is_none_or(|w| !same.contains(&w)) {
            return Ok(());
        }
        self.compare(None)?;
        Err(Stop::Other(format!("equal at {kind}")))
    }

    fn asked(&self) -> Option<Waiting> {
        Waiting::of(&mtg_room::game::short_debug(&self.there.waiting_for).chars().take_while(|c| c.is_alphanumeric()).collect::<String>())
    }

    /// Both ask for this.
    fn asks(&mut self, w: Waiting, kind: DecisionKind) -> Result<(), Stop> {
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

    fn name(&self, id: Id) -> String {
        let s = eng::shown(&self.here.engine);
        s.name_of(self.here.object(s, id).expect("a card")).to_string()
    }
}

/// Plays a board to its end; `at` says how far it came.
fn run(cards: &Cards, seed: u64, at: &mut &'static str) -> Result<(), Stop> {
    let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0xF1);
    let mut b = Both::new(board(cards, seed)).map_err(|e| Stop::Wrong(vec![e]))?;
    b.compare(Some(Waiting::Priority))?;
    *at = "the attack";
    b.play(&Do::PassTo("DeclareAttackers".into()))?;
    b.asks(Waiting::DeclareAttackers, DecisionKind::DeclareAttackers)?;
    let v = b.compare(None)?;
    let mut attacks = Vec::new();
    // "Must attack" is no matter of the reader: then all do.
    let all = !eng::must_attack(eng::shown(&b.here.engine)).is_empty();
    for (id, to) in &v.declare.as_ref().expect("an attack").asks {
        if all || r.random_bool(0.7) {
            attacks.push((b.name(*id), to.choose(r).expect("someone").map_or("player".to_string(), |t| b.name(t))));
        }
    }
    *at = "the block";
    b.play(&Do::AttackAt(attacks))?;
    b.play(&Do::PassTo("DeclareBlockers".into()))?;
    b.asks(Waiting::DeclareBlockers, DecisionKind::DeclareBlockers)?;
    let v = b.compare(None)?;
    let d = v.declare.as_ref().expect("a block");
    let mut blocks: Vec<(Id, Id)> = Vec::new();
    for (id, to) in &d.asks {
        if r.random_bool(0.7) {
            blocks.push((*id, to.choose(r).expect("someone").expect("an attacker")));
        }
    }
    blocks.retain({
        let all = blocks.clone();
        move |b| d.needs.iter().all(|n| n.0 != b.1 || all.iter().filter(|x| x.1 == b.1).count() as u32 >= n.1)
    });
    let blocks = blocks.into_iter().map(|(x, y)| (b.name(x), b.name(y))).collect();
    *at = "after the block";
    b.play(&Do::Block(blocks))?;
    b.asks(Waiting::Priority, DecisionKind::PriorityAction)?;
    b.compare(None)?;
    *at = "the end";
    Ok(())
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn crowded_boards_read_the_same() {
    let number = |n: &str| std::env::var(n).ok().map(|v| v.parse::<u64>().expect("a number"));
    let cards = format();
    if let Some(seed) = number("BOARD") {
        println!("{}", serde_json::to_string_pretty(&board(&cards, seed)).expect("JSON"));
    }
    let (from, to) = number("BOARD").map_or((0, number("BOARDS").unwrap_or(300)), |b| (b, b + 1));
    let (next, stops, wrong) = (AtomicU64::new(from), Mutex::new(BTreeMap::<String, u32>::new()), Mutex::new(Vec::new()));
    let listed = Mutex::new(Vec::<(u64, String)>::new());
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::Relaxed);
                if seed >= to {
                    return;
                }
                let mut at = "the main phase";
                let key = match run(&cards, seed, &mut at) {
                    Ok(()) => at.to_string(),
                    Err(Stop::Other(e)) => format!("{at}: {e}"),
                    Err(Stop::Wrong(d)) => {
                        wrong.lock().unwrap().push(format!("board {seed}, {at} (phase | here):\n  {}", d.join("\n  ")));
                        format!("{at}: DIFFERENT")
                    }
                };
                listed.lock().unwrap().push((seed, key.clone()));
                *stops.lock().unwrap().entry(key).or_default() += 1;
            });
        }
    });
    let (stops, wrong) = (stops.into_inner().unwrap(), wrong.into_inner().unwrap());
    stops.iter().for_each(|(k, n)| println!("{n:6}  {k}"));
    if let Ok(n) = std::env::var("LIST") {
        // The boards that stopped there.
        listed.into_inner().unwrap().iter().filter(|(_, k)| k.contains(&n)).for_each(|(b, k)| println!("{b}: {k}"));
    }
    assert!(wrong.is_empty(), "{} of {} boards differ\n{}", wrong.len(), to - from, wrong.join("\n"));
    assert!(from + 1 == to || stops.get("the end").is_some_and(|n| *n > 0), "no board came to its end");
}

/// The same boards with other cards in the opponent's hand and in both libraries: the
/// view stays the same but for `opp_hand`, which changes. (`tests/reader.rs` does this
/// at every question with dealt worlds, once the engine deals them.)
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn a_board_tells_nothing_hidden() {
    let cards = format();
    let mut changed = 0;
    for seed in 0..300 {
        let mut p = board(&cards, seed);
        let r = &mut ChaCha8Rng::seed_from_u64(seed ^ 0xF2);
        let mut any = |n: usize| (0..n).map(|_| cards.all.choose(r).expect("cards").clone()).collect::<Vec<_>>();
        (p.sides[0].library, p.sides[1].library) = (any(12), any(12));
        let see = |p: &Position| {
            let layer = Layer::new(p.engine(&mtg_aky::cards::cards().pool).expect("a board"));
            from_aky::read(&layer, Waiting::Priority, Vec::new(), &p.deck(0))
        };
        let seen = see(&p);
        let hand = p.sides[1].hand.len();
        (p.sides[1].hand, p.sides[1].library) = (any(hand), any(12));
        p.sides[0].library.reverse();
        let mut again = see(&p);
        changed += u32::from(again.opp_hand != seen.opp_hand);
        again.opp_hand.clone_from(&seen.opp_hand);
        assert!(again == seen, "board {seed}: {:?}", diff(&seen, &again));
    }
    println!("another hand in {changed} of 300");
    assert!(changed > 150, "{changed}");
}
