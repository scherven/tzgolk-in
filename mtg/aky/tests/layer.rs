//! W3's acceptance: which questions come, and with which options. Positions are
//! made on our engine alone; no phase, but for the vocabulary MTG_FORMAT is needed.
#![recursion_limit = "1024"]

use mtg_aky::act::{Act, Tgt};
use mtg_aky::layer::{Layer, Move, Status};
use mtg_aky::support::{positions, Do, Position};
use mtg_aky::view::Step;
use mtg_aky::waiting::Waiting;
use mtg_room::puzzle::{Card, Side};

fn side(hand: &[&str], battlefield: &[&str]) -> Side {
    let own = |c: &[&str]| c.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    Side { hand: own(hand), battlefield: own(battlefield).into_iter().map(Card::Name).collect(), ..Side::default() }
}

/// At the question the moves lead to.
fn at(me: Side, opp: Side, moves: Vec<Do>) -> Layer {
    Position::new(me, opp, moves).to_aky(None).unwrap_or_else(|e| panic!("{e}"))
}

fn acts(l: &Layer) -> Vec<Act> {
    l.options().iter().map(|o| o.act.clone()).collect()
}

fn step(l: &Layer) -> Step {
    mtg_aky::from_aky::step(mtg_aky::eng::shown(&l.engine).step)
}

fn name(l: &Layer, id: mtg_aky::view::Id) -> String {
    let s = mtg_aky::eng::shown(&l.engine);
    s.name_of(l.object(s, id).expect("a card")).to_string()
}

fn attack() -> Do {
    Do::PassTo("DeclareAttackers".into())
}

/// Shock can't be taken back, and every target is there: both creatures by
/// number, then the players.
#[test]
fn targets_are_sorted_and_there_is_no_way_back() {
    let l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&[], &["Runeclaw Bear"]), vec![Do::Cast("Shock".into())]);
    assert_eq!(l.waiting(), Waiting::TargetSelection);
    let acts = acts(&l);
    assert_eq!(acts.len(), 4);
    assert!(acts.windows(2).all(|w| w[0] < w[1]) && !acts.contains(&Act::Cancel));
    assert_eq!(&acts[2..], [Act::Target(Some(Tgt::Player(0))), Act::Target(Some(Tgt::Player(1)))]);
}

/// After an empty attack nobody is asked anything before the end of combat, as on phase
/// (engine-decisions.md 4.3), though both hold an instant and could cast it.
#[test]
fn an_empty_attack_asks_nothing_more() {
    let mut l = at(side(&["Shock"], &["Mountain", "Llanowar Elves"]), side(&["Shock"], &["Mountain", "Runeclaw Bear"]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    assert!(l.options().is_empty());
    let silent = l.counts.silent;
    assert_eq!(l.declare(&[], &[]), Ok(Move::Attack(vec![])));
    assert_eq!(l.settle(1000), Status::Ask(0));
    assert_eq!((l.waiting(), step(&l)), (Waiting::Priority, Step::EndCombat));
    assert!(l.counts.silent > silent, "windows passed without a word are counted");
}

/// A single creature that must attack, with one thing to attack: phase asks
/// nothing, and neither do we. The attack is counted.
#[test]
fn a_lone_juggernaut_attacks_without_a_question() {
    let mut l = at(side(&["Shock"], &["Mountain", "Juggernaut"]), side(&["Shock"], &["Mountain"]), vec![Do::PassTo("BeginCombat".into())]);
    while l.settle(1000) != Status::Over(None) && step(&l) == Step::BeginCombat {
        l.take(&l.options()[0].mv.clone()).expect("pass");
    }
    assert_eq!((l.waiting(), step(&l)), (Waiting::Priority, Step::DeclareAttackers));
    assert_eq!((l.counts.attackers, l.counts.repaired), ([1, 0], 0));
}

/// With another creature beside it there is a choice; one that leaves the
/// Juggernaut at home is put right, and counted, and that is all.
#[test]
fn who_must_attack_is_added() {
    let mut l = at(side(&[], &["Mountain", "Juggernaut", "Runeclaw Bear"]), side(&[], &["Mountain"]), vec![attack()]);
    assert_eq!(l.waiting(), Waiting::DeclareAttackers);
    let Ok(Move::Attack(sent)) = l.declare(&[], &[]) else { panic!("an attack") };
    assert_eq!((sent.len(), l.counts.repaired, l.counts.unknown.len()), (1, 1, 0));
}

/// One creature can't block a menace attacker alone. The layer asks (the question
/// of steps is `Declaration`'s), and the caller declares nothing.
#[test]
fn a_lone_blocker_and_menace() {
    let mut l = at(side(&[], &["Swamp", "Crypt Feaster"]), side(&["Shock"], &["Mountain", "Runeclaw Bear"]), vec![attack(), Do::Attack(vec!["Crypt Feaster".into()])]);
    while l.waiting() == Waiting::Priority {
        l.take(&l.options()[0].mv.clone()).expect("pass");
        l.settle(1000);
    }
    assert_eq!(l.waiting(), Waiting::DeclareBlockers);
    assert_eq!((l.declare_nothing(), l.counts.repaired), (Ok(Move::Block(vec![])), 0));
}

/// Omniscience: one option to cast the card, then paying or not.
#[test]
fn the_way_to_cast_is_asked_after_the_card() {
    let mut l = at(side(&["Shock"], &["Mountain", "Omniscience"]), side(&[], &["Forest"]), vec![]);
    let casts: Vec<_> = l.options().iter().filter(|o| matches!(o.act, Act::Cast(_))).cloned().collect();
    assert_eq!(casts.len(), 1);
    assert!(matches!(&casts[0].mv, Move::Way(w) if w.len() == 2));
    l.take(&casts[0].mv).expect("a cast");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::CastingVariantChoice));
    assert_eq!(acts(&l), [Act::CastVariant(0), Act::CastVariant(1)]);
    l.take(&l.options()[1].mv.clone()).expect("for free");
    assert_eq!((l.settle(1000), l.waiting()), (Status::Ask(0), Waiting::TargetSelection));
}

/// Two Forests and two Islands in the library: one option each and none, sorted,
/// naming the copy with the lowest number wherever it lies.
#[test]
fn a_search_does_not_tell_where_a_card_lies() {
    let search = |library: &[&str]| {
        let me = Side { library: library.iter().map(|x| x.to_string()).collect(), ..side(&["Campus Guide"], &["Forest", "Forest"]) };
        at(me, side(&[], &["Forest"]), vec![Do::Cast("Campus Guide".into()), Do::Yes])
    };
    for library in [["Forest", "Island", "Island", "Forest"], ["Island", "Forest", "Forest", "Island"]] {
        let l = search(&library);
        assert_eq!(l.waiting(), Waiting::SearchChoice);
        let acts = acts(&l);
        assert_eq!((acts.len(), &acts[0]), (3, &Act::Select(vec![])));
        assert!(acts.windows(2).all(|w| w[0] < w[1]));
        let s = mtg_aky::eng::shown(&l.engine);
        for a in &acts[1..] {
            let Act::Select(c) = a else { panic!("{a:?}") };
            let (id, n) = (c[0], name(&l, c[0]));
            let lowest = s.players[0].library.iter().filter(|&&o| s.name_of(o) == n).filter_map(|&o| l.id(s, o)).min();
            assert_eq!(lowest, Some(id), "{n}");
        }
    }
}

/// The types of my deck and of the board, no others; the rest are counted.
#[test]
fn creature_types_that_matter_are_offered() {
    let l = at(side(&["Banner of Kinship"], &["Forest", "Forest", "Forest", "Forest", "Forest", "Llanowar Elves"]), side(&[], &["Healer's Hawk"]),
        vec![Do::Cast("Banner of Kinship".into())]);
    assert_eq!(l.waiting(), Waiting::NamedChoice);
    let names: Vec<_> = acts(&l).into_iter().map(|a| if let Act::Named(t) = a { t.0 } else { panic!("{a:?}") }).collect();
    assert_eq!(names, ["Bird", "Druid", "Elf"], "by text, as every list");
    assert!(l.counts.cut.values().sum::<u32>() > 300);
}

/// A dealt world asks the same: the options are listed from the world itself.
#[test]
fn a_world_asks_the_same_question() {
    for p in positions() {
        let l = p.to_aky(None).unwrap_or_else(|e| panic!("{}: {e}", p.name));
        let Some(seat) = mtg_aky::eng::seat(&l.engine) else { panic!("{}", p.name) };
        for seed in 0..5 {
            let w = l.deal(seat, seed).unwrap_or_else(|e| panic!("{}: {e}", p.name));
            assert_eq!((w.waiting(), w.options()), (l.waiting(), l.options()), "{} seed {seed}", p.name);
        }
    }
}

/// What a world holds follows from what the seat knows and the seed. Two worlds
/// of one game know the same, so dealing either with a seed gives one world: were
/// the unknown cards shuffled from where they really lie, it would not.
#[test]
fn a_world_tells_nothing_of_the_true_one() {
    let hidden = |l: &Layer| {
        let s = mtg_aky::eng::shown(&l.engine);
        s.players.iter().map(|p| (p.hand.iter().map(|&o| s.name_of(o).to_string()).collect::<Vec<_>>(), p.library.iter().map(|&o| s.name_of(o).to_string()).collect::<Vec<_>>())).collect::<Vec<_>>()
    };
    let library = ["Shock", "Forest", "Runeclaw Bear", "Craw Wurm", "Healer's Hawk", "Pacifism", "Island", "Swamp"].map(String::from).to_vec();
    let opp = Side { library, ..side(&["Giant Growth", "Serra Angel", "Abrade"], &["Forest"]) };
    let l = at(side(&["Shock"], &["Mountain"]), opp, vec![]);
    let deal = |l: &Layer, seed| l.deal(0, seed).expect("a world");
    let (a, b) = (deal(&l, 1), deal(&l, 2));
    assert_ne!(hidden(&a), hidden(&b), "the seed counts");
    assert_ne!(hidden(&a), hidden(&l), "and something is dealt");
    for seed in 3..20 {
        assert_eq!(hidden(&deal(&a, seed)), hidden(&deal(&b, seed)), "seed {seed}");
        assert_eq!(hidden(&deal(&a, seed)), hidden(&deal(&l, seed)), "seed {seed}");
    }
}

/// A look-ahead copy lists no options, but its moves are the same ones.
#[test]
fn looking_ahead_sees_the_same_moves() {
    for p in positions() {
        let l = p.to_aky(None).unwrap_or_else(|e| panic!("{}: {e}", p.name));
        let mut a = l.look_ahead();
        assert_eq!(a.settle(1000), Status::Ask(mtg_aky::eng::seat(&l.engine).expect("a question")), "{}", p.name);
        let (mut ours, theirs) = (l.options().iter().map(|o| o.mv.clone()).collect::<Vec<_>>(), a.moves());
        ours.retain(|m| !theirs.contains(m));
        assert_eq!((ours, l.options().len()), (vec![], theirs.len()), "{}", p.name);
    }
}

/// Every question kind of whole random games is known, every move is accepted, the
/// options are in order and none twice, a look-ahead copy has the same moves, and the
/// view can be made. Decks as people build them, and decks of any cards of the format.
/// MTG_GAMES: how many (1,000).
#[test]
fn random_games_ask_only_what_is_known() {
    let games: u64 = std::env::var("MTG_GAMES").map_or(1000, |n| n.parse().expect("a number"));
    let threads = 2;
    let all = std::thread::scope(|s| {
        let runs: Vec<_> = (0..threads).map(|t| s.spawn(move || (t..games).step_by(threads as usize).map(|seed| games::play(seed, seed % 2 == 1)).fold(games::Seen::default(), games::Seen::and))).collect();
        runs.into_iter().map(|r| r.join().expect("a game panicked")).fold(games::Seen::default(), games::Seen::and)
    });
    println!("{all}");
    assert!(all.unknown.is_empty(), "{:?}", all.unknown);
    assert_eq!(all.unended, 0);
}

mod games {
    use std::collections::BTreeMap;
    use std::fmt;
    use std::sync::{Arc, OnceLock};

    use antikythera_core::card::CardRef;
    use antikythera_core::engine::GameConfig;
    use antikythera_core::ids::PlayerId;
    use mtg_aky::cards::cards;
    use mtg_aky::layer::{Counts, Layer, Status};
    use mtg_aky::view::Id;
    use mtg_aky::waiting::Waiting;
    use mtg_aky::{eng, from_aky};
    use rand::seq::{IndexedRandom, SliceRandom};
    use rand::{Rng, SeedableRng};
    use rand_chacha::ChaCha8Rng;

    #[derive(Default)]
    pub struct Seen {
        pub games: u32,
        pub unended: u32,
        pub turns: u32,
        pub asked: BTreeMap<String, u32>,
        /// By the engine's kind, forced and silent ones too, and the card where the name
        /// depends on it.
        pub unknown: BTreeMap<String, u32>,
        pub counts: Counts,
        pub by_card: BTreeMap<String, u32>,
        /// The longest list of options.
        pub most: (usize, String),
    }

    impl Seen {
        pub fn and(mut self, o: Seen) -> Seen {
            self.games += o.games;
            self.unended += o.unended;
            self.turns += o.turns;
            for (a, b) in [(&mut self.asked, o.asked), (&mut self.unknown, o.unknown), (&mut self.by_card, o.by_card)] {
                b.into_iter().for_each(|(k, n)| *a.entry(k).or_default() += n);
            }
            self.most = self.most.max(o.most);
            let (a, b) = (&mut self.counts, o.counts);
            (a.steps, a.silent, a.forced, a.repaired) = (a.steps + b.steps, a.silent + b.silent, a.forced + b.forced, a.repaired + b.repaired);
            self
        }
    }

    impl fmt::Display for Seen {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let per = |n: u32| f64::from(n) / f64::from(self.games);
            writeln!(f, "{} games, {:.1} turns; per game {:.1} steps of the engine, {:.1} silent, {:.1} forced, {:.3} repaired", self.games, per(self.turns), per(self.counts.steps), per(self.counts.silent), per(self.counts.forced), per(self.counts.repaired))?;
            writeln!(f, "most options: {:?}", self.most)?;
            self.asked.iter().try_for_each(|(k, n)| writeln!(f, "  {k}: {:.3}", per(*n)))?;
            self.by_card.iter().try_for_each(|(k, n)| writeln!(f, "  {k}: {n}"))
        }
    }

    /// 40 cards: a deck of the file of human decks, or any 24 of the format and lands.
    fn deck(r: &mut ChaCha8Rng, any: bool) -> Vec<CardRef> {
        static DECKS: OnceLock<Vec<Vec<CardRef>>> = OnceLock::new();
        static ALL: OnceLock<Vec<CardRef>> = OnceLock::new();
        let table = cards();
        if any {
            let all = ALL.get_or_init(|| mtg_ai::ctx::ctx().vocab.names.iter().filter_map(|n| table.deck(&[n.clone()]).ok()).flatten().collect());
            let lands = table.deck(&["Plains", "Island", "Swamp", "Mountain", "Forest"].map(String::from)).expect("basic lands");
            // Castable: every colour is there.
            let mut out: Vec<CardRef> = (0..24).map(|_| *all.choose(r).expect("cards")).collect();
            (0..20).for_each(|k| out.push(lands[k % 5]));
            return out;
        }
        let decks = DECKS.get_or_init(|| {
            let file = std::env::var("MTG_HUMAN_DECKS").expect("MTG_HUMAN_DECKS: the file of human decks");
            let text = std::fs::read_to_string(file).expect("the decks");
            // A few hold a card the engine doesn't have: those are left out.
            text.lines().filter_map(|l| {
                let v: serde_json::Value = serde_json::from_str(l).expect("a deck");
                let names: Vec<String> = serde_json::from_value(v["deck"].clone()).expect("names");
                table.deck(&names).ok()
            }).collect()
        });
        decks.choose(r).expect("decks").clone()
    }

    pub fn start(seed: u64, any: bool) -> (Layer, ChaCha8Rng) {
        let mut r = ChaCha8Rng::seed_from_u64(seed);
        let decks = vec![deck(&mut r, any), deck(&mut r, any)];
        let config = GameConfig { decks, starting_life: 20, seed, logging: false, sideboards: Vec::new() };
        (Layer::new(eng::start(cards().pool.clone(), &config, PlayerId((seed / 2 % 2) as u8))), r)
    }

    /// Some of the creatures that can, at anything.
    pub fn declaration(l: &Layer, r: &mut ChaCha8Rng) -> (Vec<(Id, Option<Id>)>, Vec<(Id, Id)>) {
        let d = from_aky::declare(l);
        let (mut attacks, mut blocks) = (Vec::new(), Vec::new());
        for (x, at) in &d.asks {
            let some = r.random_bool(0.5).then(|| *at.choose(r).expect("something to attack or block"));
            match some {
                Some(at) if d.blocking => blocks.push((*x, at.expect("an attacker"))),
                Some(at) => attacks.push((*x, at)),
                None => {}
            }
        }
        attacks.shuffle(r);
        (attacks, blocks)
    }

    pub fn play(seed: u64, any: bool) -> Seen {
        let (mut l, mut r) = start(seed, any);
        let mut seen = Seen { games: 1, ..Seen::default() };
        let deck = Arc::new(Vec::new());
        let began = std::time::Instant::now();
        for n in 0.. {
            match l.settle(20_000) {
                Status::Ask(seat) => assert_eq!(Some(seat), eng::seat(&l.engine)),
                Status::Over(_) => break,
                Status::TooLong => {
                    seen.unended += 1;
                    break;
                }
            }
            let w = l.waiting();
            *seen.asked.entry(w.name().to_string()).or_default() += 1;
            let kind = format!("{:?}", l.engine.current().decision().expect("a question").kind);
            let kind = kind.split([' ', '{']).next().expect("a name").to_string();
            if ["ChooseCard", "ChooseOption", "SearchLibrary", "Discard", "Edict", "PayOrCounter"].contains(&kind.as_str()) {
                let s = eng::shown(&l.engine);
                let by = eng::resolving(&l.engine).map_or("-", |id| s.name_of_or_lki(s.objects[id].ability.map_or(id, |a| a.source)));
                *seen.by_card.entry(format!("{kind} {w:?} {by}")).or_default() += 1;
            }
            if n % 7 == 0 {
                from_aky::view(&l, &deck);
                // What a look-ahead copy can do is the same.
                let mut a = l.look_ahead();
                assert!(matches!(a.settle(1000), Status::Ask(_)));
                let theirs = a.moves();
                assert!(theirs.len() == l.options().len() && l.options().iter().all(|o| theirs.contains(&o.mv)), "game {seed}, {kind}");
            }
            if matches!(w, Waiting::DeclareAttackers | Waiting::DeclareBlockers) {
                assert!(l.options().is_empty());
                let (attacks, blocks) = declaration(&l, &mut r);
                l.declare(&attacks, &blocks).unwrap_or_else(|e| panic!("game {seed}, {w:?}: {e}"));
                continue;
            }
            let o = l.options();
            if o.len() > seen.most.0 {
                seen.most = (o.len(), format!("{w:?} in game {seed}"));
            }
            assert!(o.len() > 1, "game {seed}: {w:?} with {} options", o.len());
            assert!(matches!(w, Waiting::AssignCombatDamage | Waiting::AssignBlockerDamage) || o.windows(2).all(|x| x[0].act < x[1].act), "game {seed}, {w:?}: {o:?}");
            let mv = o.choose(&mut r).expect("options").mv.clone();
            l.take(&mv).unwrap_or_else(|e| panic!("game {seed}, {w:?}, {mv:?}: {e}"));
        }
        assert_eq!(*eng::unforeseen(&l.engine), Default::default());
        if began.elapsed().as_secs() > 1 {
            println!("game {seed}: {:?}, {} steps, {} objects, most options {:?}", began.elapsed(), l.counts.steps, l.engine.state().objects.len(), seen.most);
        }
        seen.turns = l.engine.state().turn_number;
        seen.unknown = l.counts.unknown.clone();
        seen.counts = l.counts;
        seen
    }
}
