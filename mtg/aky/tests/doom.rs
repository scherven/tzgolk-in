//! W6's acceptance for `floor/doom.rs`: positions with the options that are a sure
//! loss. Each is judged by phase's `mtg_ai::doom` too, so that what is wanted here is
//! what phase says, but where the case names a difference.
#![recursion_limit = "1024"]

use engine::types::player::PlayerId;
use mtg_ai::doom as phases;
use mtg_aky::floor::{doom, Trouble};
use mtg_aky::support::Position;
use mtg_aky::act::Act;
use mtg_aky::layer::{Layer, Status};
use mtg_aky::view::Step;
use mtg_aky::waiting::Waiting;
use mtg_aky::{from_aky, from_phase, steps, words};
use rand::Rng as _;
use rand_chacha::rand_core::SeedableRng as _;
use rand_chacha::ChaCha8Rng;

struct Case {
    about: &'static str,
    /// Seat 1 is active and attacks or casts; seat 0 answers.
    position: serde_json::Value,
    /// Beginnings of the options that lose; in a step "stay" or "block".
    dead: &'static [&'static str],
    /// Why phase says otherwise (it then calls nothing dead).
    not_on_phase: Option<&'static str>,
}

fn cases() -> Vec<Case> {
    use serde_json::json;
    let attack = |life: i32, hand: &[&str], mine: &[&str], theirs: &[&str], block: bool| {
        let mut moves = vec![json!({"pass_to": "DeclareAttackers"}), json!({"attack": theirs})];
        if block {
            moves.push(json!({"pass_to": "DeclareBlockers"}));
        }
        json!({"name": "x", "theirs": true, "sides": [{"life": life, "hand": hand, "battlefield": mine}, {"battlefield": theirs}], "moves": moves})
    };
    let shock = |life: i32, hand: &[&str]| {
        json!({"name": "x", "theirs": true, "sides": [{"life": life, "hand": hand, "battlefield": ["Island", "Island", "Mountain"]}, {"hand": ["Shock"], "battlefield": ["Mountain"]}],
            "moves": [{"cast": "Shock"}, {"target": "me"}]})
    };
    // Four to each player: at four each the game is drawn.
    let rift = |life: i32, theirs: i32| {
        json!({"name": "x", "theirs": true, "sides": [{"life": life, "hand": ["Negate"], "battlefield": ["Island", "Island"]}, {"life": theirs, "hand": ["Flame Rift"], "battlefield": ["Mountain", "Mountain"]}],
            "moves": [{"cast": "Flame Rift"}]})
    };
    let mut second_hit = attack(2, &["Shock"], &["Mountain"], &["Swiftblade Vindicator"], true);
    second_hit["moves"].as_array_mut().expect("moves").push(json!({"pass_to": "CombatDamage"}));
    let forests = ["Forest"; 4];
    let case = |about, position, dead| Case { about, position, dead, not_on_phase: None };
    vec![
        case("only the flash blocker saves me", attack(3, &["Yeva, Nature's Herald"], &forests, &["Centaur Courser"], false), &["PassPriority"]),
        case("one more life and nothing is lost", attack(4, &["Yeva, Nature's Herald"], &forests, &["Centaur Courser"], false), &[]),
        case("nothing saves me: then none is called dead", attack(3, &["Yeva, Nature's Herald"], &forests, &["Centaur Courser", "Craw Wurm"], false), &[]),
        case("the only blocker has to block", attack(3, &[], &["Forest", "Llanowar Elves"], &["Centaur Courser"], true), &["stay"]),
        case("a block isn't needed", attack(4, &[], &["Forest", "Llanowar Elves"], &["Centaur Courser"], true), &[]),
        case("trample goes through the blocker: lost either way", attack(1, &[], &["Forest", "Llanowar Elves"], &["Aggressive Mammoth"], true), &[]),
        case("a counterspell or death", shock(2, &["Negate"]), &["PassPriority"]),
        case("another spell doesn't help", shock(2, &["Negate", "Shock"]), &["PassPriority"]),
        case("the burn doesn't kill", shock(3, &["Negate"]), &[]),
        case("removal can wait for the blocks", attack(3, &["Shock"], &["Mountain"], &["Runeclaw Bear", "Llanowar Elves"], false), &[]),
        case("after the blocks it can't", attack(3, &["Shock"], &["Mountain"], &["Runeclaw Bear", "Llanowar Elves"], true), &["PassPriority"]),
        case("removal that isn't enough", attack(3, &["Shock"], &["Mountain"], &["Centaur Courser"], true), &[]),
        case("what kills us both is a draw, no loss", rift(4, 4), &[]),
        case("what kills me alone is one", rift(4, 5), &["PassPriority"]),
        case("double strike: there is time between the two hits", attack(2, &["Shock"], &["Mountain"], &["Swiftblade Vindicator"], true), &[]),
        case("double strike: the second hit is still to come", second_hit, &["PassPriority"]),
    ]
}

fn position(c: &Case) -> Position {
    serde_json::from_value(c.position.clone()).unwrap_or_else(|e| panic!("{}: {e}", c.about))
}

/// Whether exactly the options wanted are dead; else what is.
fn check(about: &str, dead: &[bool], options: &[String], wanted: &[&str]) -> Option<String> {
    let want: Vec<bool> = options.iter().map(|o| wanted.iter().any(|w| o.starts_with(w))).collect();
    let missing: Vec<_> = wanted.iter().filter(|w| !options.iter().any(|o| o.starts_with(**w))).collect();
    (dead != want || !missing.is_empty()).then(|| format!("{about}: {:?}, wanted {wanted:?}", options.iter().zip(dead).collect::<Vec<_>>()))
}

fn step_words(d: &mtg_ai::combat::Declaration) -> Vec<String> {
    d.options().iter().map(|o| if *o == mtg_ai::combat::To::Stay { "stay".into() } else { "block".into() }).collect()
}

/// Needs MTG_FORMAT=set:FDN and the card data.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn phase_calls_the_same_options_a_sure_loss() {
    let me = PlayerId(0);
    let mut wrong = Vec::new();
    for c in cases() {
        let p = position(&c);
        let (state, _) = p.to_phase().unwrap_or_else(|e| panic!("{}: {e}", c.about));
        let d = from_phase::asked(&state, me, &p.names(0)).unwrap_or_else(|e| panic!("{}: {e}", c.about));
        let view = from_phase::view(&d).expect("a view");
        let actions: Vec<_> = d.candidates.iter().map(|c| &c.action).collect();
        let options = d.step.as_ref().map_or(phases::Options::Actions(&actions), phases::Options::Step);
        let dead = phases::doomed(&mtg_room::obs::sample_world(&state, me), me, options);
        let names = d.step.as_ref().map_or_else(|| view.options.iter().map(|o| words::describe(&view, o)).collect(), step_words);
        let wanted = if c.not_on_phase.is_some() { &[] } else { c.dead };
        wrong.extend(check(c.about, &dead, &names, wanted));
        // Where something dies the view must have shown the danger, or nobody would look.
        if dead.contains(&true) && !doom::threatened(&view) {
            wrong.push(format!("{}: no danger in the view", c.about));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The options here and which of them are called dead, in worlds dealt from `seed` on.
fn ours(c: &Case, seed: u64) -> (Vec<String>, Vec<bool>) {
    let p = position(c);
    let layer = p.to_aky(None).unwrap_or_else(|e| panic!("{}: {e}", c.about));
    let view = from_aky::view(&layer, &p.deck(0));
    let step = steps::start(&view);
    let deal = |k: u64| layer.deal(0, seed * 1000 + k).unwrap_or_else(|e| panic!("{}: {e}", c.about));
    let mut trouble = Trouble::default();
    let dead = doom::doomed(&deal(0), &mut |k, _| Some(deal(1 + k)), &view, step.as_ref(), &mut trouble);
    assert_eq!(trouble, Trouble::default(), "{}", c.about);
    (step.as_ref().map_or_else(|| view.options.iter().map(|o| words::describe(&view, o)).collect(), step_words), dead)
}

/// The same here, without trouble. Needs what the other needs, and the layer.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn sure_losses_are_seen() {
    let mut wrong = Vec::new();
    for c in cases().iter().chain(&only_here()) {
        let (names, dead) = ours(c, 1);
        wrong.extend(check(c.about, &dead, &names, c.dead));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What isn't looked at on phase, or isn't asked for there.
fn only_here() -> Vec<Case> {
    use serde_json::json;
    let after_no_block = |life: i32, hand: &[&str], mine: &[&str], theirs: &[&str], to: &str| {
        json!({"name": "x", "theirs": true, "sides": [{"life": life, "hand": hand, "battlefield": mine}, {"battlefield": theirs}],
            "moves": [{"pass_to": "DeclareAttackers"}, {"attack": theirs}, {"pass_to": to}]})
    };
    let mut pet = after_no_block(2, &["Giant Growth", "Shock", "Fatal Push"], &["Rugged Highlands", "Blood Pet"], &["Runeclaw Bear"], "DeclareBlockers");
    pet["moves"].as_array_mut().expect("moves").push(json!({"block": []}));
    let mut altar = after_no_block(1, &["Giant Growth", "Shock"], &["Rugged Highlands", "Ashnod's Altar", "Goblin Arsonist"], &["Llanowar Elves"], "DeclareBlockers");
    altar["moves"].as_array_mut().expect("moves").push(json!({"block": []}));
    let case = |about, position, dead| Case { about, position, dead, not_on_phase: None };
    vec![
        case("a creature sacrificed for mana pays for the spell that saves me", pet, &["PassPriority"]),
        case("one sacrificed for mana nobody needs: its death saves me", altar, &["PassPriority"]),
        case("a creature that can block both", after_no_block(2, &[], &["Palace Guard", "Llanowar Elves"], &["Runeclaw Bear", "Grizzly Bears"], "DeclareBlockers"), &[]),
        case("two that can block one each", after_no_block(2, &[], &["Runeclaw Bear", "Llanowar Elves"], &["Runeclaw Bear", "Grizzly Bears"], "DeclareBlockers"), &["stay"]),
    ]
}

/// The engine lists X up to 30. Where even that isn't enough and I could pay for more,
/// nobody looked at what saves me: no sure loss.
#[test]
#[ignore = "needs MTG_FORMAT"]
fn an_x_beyond_the_list_may_save_me() {
    let look = |lands: usize| {
        let mut mine = vec!["Plains"];
        mine.resize(lands, "Island");
        let giants = ["Ghalta, Primal Hunger", "Koma, World-Eater", "Craw Wurm", "Colossal Dreadmaw"];
        let p: Position = serde_json::from_value(serde_json::json!({"name": "x", "theirs": true,
            "sides": [{"life": 1, "hand": ["Sphinx's Revelation"], "battlefield": mine, "library": vec!["Island"; 60]}, {"battlefield": giants}],
            "moves": [{"pass_to": "DeclareAttackers"}, {"attack": giants}, {"pass_to": "DeclareBlockers"}]})).expect("a position");
        let layer = p.to_aky(None).expect("a position");
        let view = from_aky::view(&layer, &p.deck(0));
        let mut trouble = Trouble::default();
        let deal = |k: u64| layer.deal(0, k).expect("a world");
        let dead = doom::lost(&deal(0), &mut |k, _| Some(deal(1 + k)), &view, None, 4_000, &mut trouble);
        assert_eq!(trouble, Trouble::default());
        view.options.iter().map(|o| words::describe(&view, o)).zip(dead).map(|(o, d)| (o.split([':', ',']).next().expect("a word").to_string(), d)).collect::<Vec<_>>()
    };
    // 32 damage at 1 life: X = 32 saves me. With 20 lands X is 17 at most, and all is looked at.
    let of = |spell: bool| vec![("PassPriority".to_string(), true), ("CastSpell".to_string(), spell)];
    assert_eq!((look(20), look(35)), (of(true), of(false)));
}

/// A card drawn on the way might save me: a loss has to hold in three worlds. Half of
/// this library is counterspells, and only a drawn one helps after Think Twice.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn what_could_be_drawn_is_no_sure_loss() {
    let library: Vec<&str> = (0..20).map(|k| if k % 2 == 0 { "Negate" } else { "Island" }).collect();
    let c = Case {
        about: "a counterspell to draw",
        position: serde_json::json!({"name": "x", "theirs": true, "sides": [{"life": 2, "hand": ["Think Twice", "Cancel"], "battlefield": ["Island", "Island", "Island", "Island"], "library": library},
            {"hand": ["Shock"], "battlefield": ["Mountain"]}], "moves": [{"cast": "Shock"}, {"target": "me"}]}),
        dead: &["PassPriority"],
        not_on_phase: None,
    };
    let mut lost = 0;
    for seed in 1..=60 {
        let (names, dead) = ours(&c, seed);
        assert_eq!((names.len(), check(c.about, &dead, &names, &["PassPriority", "CastSpell: Think Twice"]).is_none() || check(c.about, &dead, &names, c.dead).is_none()), (3, true), "{names:?} {dead:?}");
        lost += u32::from(dead.iter().filter(|x| **x).count() == 2);
    }
    // One world alone would say so half the time, three an eighth.
    assert!(lost <= 16, "called a loss with {lost} of 60 seeds");
}

/// A board of random cards on which seat 1 attacks seat 0 or has a burn spell at it, with
/// little life left.
fn danger(seed: u64) -> serde_json::Value {
    use antikythera_core::card::{CardType, Keyword};
    use rand::seq::IndexedRandom as _;
    let pool = &mtg_aky::cards::cards().pool;
    let (mut creatures, mut quick, mut walkers) = (Vec::new(), Vec::new(), Vec::new());
    for n in &mtg_ai::ctx::ctx().vocab.names {
        let Some(c) = pool.lookup(n).and_then(|r| pool.get(r).printed.as_ref()) else { continue };
        if c.types.contains(CardType::Creature) {
            creatures.push(n.as_str());
        }
        if c.types.contains(CardType::Planeswalker) {
            walkers.push(n.as_str());
        }
        if c.types.contains(CardType::Instant) || c.keywords.contains(Keyword::Flash) {
            quick.push(n.as_str());
        }
    }
    let r = &mut ChaCha8Rng::seed_from_u64(seed);
    let some = |from: &[&str], n: std::ops::RangeInclusive<usize>, r: &mut ChaCha8Rng| (0..r.random_range(n)).map(|_| from.choose(r).expect("cards").to_string()).collect::<Vec<_>>();
    let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let mut mine = some(&lands, 1..=7, r);
    mine.extend(some(&creatures, 0..=3, r));
    mine.extend(some(&walkers, 0..=1, r).into_iter().filter(|_| seed % 7 == 0));
    let hand = some(&quick, 0..=3, r);
    let theirs = some(&creatures, 1..=4, r);
    let life = r.random_range(1..=9);
    let (theirs_too, burn) = (theirs.clone(), r.random_range(0..4) == 0);
    let mut field: Vec<String> = some(&lands, 1..=1, r);
    field.push("Mountain".into());
    field.extend(theirs);
    let moves = if burn {
        serde_json::json!([{"cast": "Shock"}, {"target": "me"}])
    } else {
        let mut m = vec![serde_json::json!({"pass_to": "DeclareAttackers"}), serde_json::json!({ "attack": theirs_too }), serde_json::json!("resolve")];
        if r.random_bool(0.6) {
            m.push(serde_json::json!({"pass_to": "DeclareBlockers"}));
        }
        m.into()
    };
    serde_json::json!({"name": format!("danger {seed}"), "theirs": true, "sides": [{"life": if burn { life.min(2) } else { life }, "hand": hand, "battlefield": mine}, {"battlefield": field, "hand": ["Shock"]}], "moves": moves})
}

/// Plays on by chance from option `k` of the question or step, the opponent only passing:
/// whether I am alive when the danger is over. A sure loss never is.
fn lives(world: &Layer, step: Option<&mtg_ai::combat::Declaration>, k: usize, r: &mut ChaCha8Rng) -> bool {
    let mut l = world.clone();
    let block = |l: &mut Layer, d: &mtg_ai::combat::Declaration, first: Option<usize>, r: &mut ChaCha8Rng| {
        let mut d = d.clone();
        let mut next = first.unwrap_or_else(|| r.random_range(0..d.options().len()));
        while d.choose(next) {
            next = r.random_range(0..d.options().len());
        }
        let (attacks, blocks) = steps::finished(&d);
        l.declare(&attacks, &blocks).expect("a legal block");
    };
    match step {
        Some(d) => block(&mut l, d, Some(k), r),
        None => l.take(&world.options()[k].mv.clone()).expect("an option"),
    }
    for _ in 0..500 {
        let seat = match l.settle(20_000) {
            Status::Over(winner) => return winner != Some(1),
            Status::TooLong | Status::TooMany => return true,
            Status::Ask(seat) => seat,
        };
        let v = from_aky::view(&l, &Default::default());
        if v.ask.waiting == Waiting::Priority {
            let fight = matches!(v.step, Step::DeclareAttackers | Step::DeclareBlockers | Step::CombatDamage);
            if v.stack.is_empty() && !(fight && v.attackers().iter().any(|a| a.at.is_none())) {
                return true;
            }
        }
        if v.declare.is_some() {
            match steps::start(&v).filter(|_| seat == 0) {
                Some(d) => block(&mut l, &d, None, r),
                None => drop(l.declare_nothing().expect("no declaration")),
            }
            continue;
        }
        let pass = l.options().iter().position(|o| o.act == Act::Pass);
        let k = match pass {
            Some(k) if seat == 1 || r.random_bool(0.5) => k,
            _ => r.random_range(0..l.options().len()),
        };
        l.take(&l.options()[k].mv.clone()).expect("an option");
    }
    true
}

/// Both on random boards, set up in both engines at the same question. Where they
/// differ is printed, and counted by who says "dead". Of what is called dead here, 200
/// games played on by chance lose every one.
/// MTG_DOOM_BOARDS=N, MTG_DOOM_SEED=N.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn sure_losses_are_phases_on_random_boards() {
    let num = |name: &str, or: u64| std::env::var(name).map_or(or, |n| n.parse().expect("a number"));
    let (n, from) = (num("MTG_DOOM_BOARDS", 1500), num("MTG_DOOM_SEED", 1));
    let me = PlayerId(0);
    let (mut both, mut only_phase, mut only_here, mut asked, mut with_dead, mut skipped) = (0, 0, Vec::new(), 0, 0, std::collections::BTreeMap::<String, u32>::new());
    let mut troubles = Trouble::default();
    let (mut played, mut alive, mut short, mut unseen, mut panics) = (0, 0, 0, Vec::new(), Vec::new());
    // 103807: four triggers of mine at once. 108146: over 400 questions.
    for seed in (from..from + n).chain([103_807, 108_146]) {
        let p: Position = serde_json::from_value(danger(seed)).expect("a position");
        let one = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Vec<(String, bool, bool)>, String> {
            let (state, start) = p.to_phase()?;
            let layer = p.to_aky(Some(&start)).map_err(|e| format!("ours, {}", e.split(':').next().unwrap_or_default()))?;
            if state.waiting_for.acting_player() != Some(me) || mtg_aky::eng::seat(&layer.engine) != Some(0) {
                return Err("not mine to answer".into());
            }
            let d = from_phase::asked(&state, me, &p.names(0)).map_err(|e| format!("not asked: {}", e.split(':').next().unwrap_or_default()))?;
            let (a, b) = (from_phase::view(&d)?, from_aky::view(&layer, &p.deck(0)));
            if a.ask.waiting != b.ask.waiting || a.step != b.step {
                return Err("another question".into());
            }
            let actions: Vec<_> = d.candidates.iter().map(|c| &c.action).collect();
            let options = d.step.as_ref().map_or(phases::Options::Actions(&actions), phases::Options::Step);
            let theirs = phases::doomed(&mtg_room::obs::sample_world(&state, me), me, options);
            let step = steps::start(&b);
            let world = layer.deal(0, 1)?;
            let mut trouble = Trouble::default();
            let mut more = |k: u64, t: &mut Trouble| layer.deal(0, 100 + k).map_err(|e| t.add(e.to_string())).ok();
            let ours = doom::doomed(&world, &mut more, &b, step.as_ref(), &mut trouble);
            std::mem::take(&mut trouble.seen).into_iter().for_each(|(k, n)| *troubles.seen.entry(k).or_default() += n);
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            for k in (0..ours.len()).filter(|&k| ours[k]) {
                played += 200;
                if (0..200).any(|_| lives(&world, step.as_ref(), k, &mut rng)) {
                    println!("{} ALIVE after option {k}, called dead", p.name);
                    alive += 1;
                }
            }
            let names = |v: &mtg_aky::view::View, d: Option<&mtg_ai::combat::Declaration>| -> Vec<String> {
                match d {
                    None => v.options.iter().map(|o| words::describe(v, o)).collect(),
                    Some(d) => d.options().iter().map(|o| format!("{:?} {o:?}", d.asked())).collect(),
                }
            };
            let (x, y) = (names(&a, d.step.as_ref()), names(&b, step.as_ref()));
            let mut out: Vec<(String, bool, bool)> = Vec::new();
            for (k, name) in y.iter().enumerate() {
                let Some(j) = x.iter().position(|n| n == name) else { return Err(format!("other options: {name} not in {x:?}")) };
                out.push((name.clone(), theirs[j], ours[k]));
            }
            // A sure loss on phase alone may have two reasons, both shown and not assumed:
            // all options are lost, or 400 questions weren't enough here.
            if out.iter().any(|x| x.1 && !x.2) {
                let mut lost = |budget| doom::lost(&world, &mut more, &b, step.as_ref(), budget, &mut trouble);
                if !lost(400).iter().all(|x| *x) {
                    let enough = lost(100_000);
                    for (k, x) in out.iter().enumerate().filter(|(_, x)| x.1 && !x.2) {
                        if enough[k] { short += 1 } else { unseen.push(format!("{}: {}", p.name, x.0)) }
                    }
                }
                assert_eq!(trouble, Trouble::default());
            }
            Ok(out)
        }))
        .unwrap_or_else(|_| {
            panics.push(p.name.clone());
            Err("panic".into())
        });
        match one {
            Err(why) => *skipped.entry(why.split([':', '(', '[']).next().unwrap_or_default().into()).or_default() += 1,
            Ok(list) => {
                asked += 1;
                with_dead += u32::from(list.iter().any(|x| x.1 || x.2));
                if list.iter().any(|x| x.1 != x.2) {
                    println!("{} {}: {list:?}\n  {}", p.name, if list.iter().any(|x| x.2 && !x.1) { "HERE" } else { "PHASE" }, serde_json::to_string(&danger(seed)).expect("JSON"));
                }
                for (name, theirs, ours) in list {
                    match (theirs, ours) {
                        (true, true) => both += 1,
                        (true, false) => only_phase += 1,
                        (false, true) => only_here.push(format!("{}: {name}", p.name)),
                        _ => {}
                    }
                }
            }
        }
    }
    println!("{asked} boards, {with_dead} with a sure loss; dead options: {both} on both, {only_phase} on phase alone ({short} for want of questions), {} here alone; {alive} of them lived in {played} games; skipped {skipped:?}; {troubles:?}", only_here.len());
    assert!(panics.is_empty(), "panics: {panics:?}");
    assert_eq!(alive, 0, "called dead and alive");
    assert!(both > 0 && troubles == Trouble::default());
    assert!(unseen.is_empty(), "{} sure losses of phase's not seen here: {unseen:#?}", unseen.len());
}
