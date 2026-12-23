//! W3's declarations against phase's: whatever creatures are sent, `Layer::complete` makes of
//! it what `mtg-play` makes of it on phase (combat.md 4.3 and 4.5), and an attack or block is
//! asked for exactly where phase has more than one. Boards full of creatures that must attack,
//! must block, can't alone, need two or three blockers or cost mana, few of them in FDN.
//!
//! Needs MTG_FORMAT and the card data. BOARDS: how many (300), BOARD: this one alone.
#![recursion_limit = "1024"]

use std::collections::BTreeMap;

use antikythera_core::state::Target;
use engine::game::combat::{complete_attacker_proposals, complete_blocker_proposals, AttackTarget, CombatTaxPosture};
use engine::types::actions::GameAction;
use engine::types::game_state::{GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use mtg_aky::layer::{Layer, Move, Status};
use mtg_aky::support::{Do, Position};
use mtg_aky::view::Id;
use mtg_aky::waiting::Waiting;
use mtg_aky::{eng, from_aky, steps};
use mtg_room::puzzle::{Card, Side};
use rand::seq::IndexedRandom as _;
use rand::{Rng as _, SeedableRng as _};
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
mod pair;

use pair::Pair;

/// Attack and block with rules of their own, and some without.
const CREATURES: [&str; 19] = [
    "Juggernaut", "Berserkers of Blood Ridge", "Goblin Brigand", "Bonded Construct", "Jackal Familiar", "Mogg Flunkies", "Loyal Pegasus", "Ember Beast", "Prized Unicorn",
    "Palace Guard", "Razorgrass Screen", "Boggart Brute", "Pathrazer of Ulamog", "Breaker of Armies", "Craw Wurm", "Runeclaw Bear", "Wind Drake", "Giant Spider", "Serra Angel",
];
const OTHERS: [&str; 3] = ["Ghostly Prison", "Kaito, Cunning Infiltrator", "Goblin War Drums"];

fn board(r: &mut ChaCha8Rng) -> Position {
    let side = |r: &mut ChaCha8Rng| {
        let n = r.random_range(1..=5);
        let mut names: Vec<&str> = (0..n).map(|_| *CREATURES.choose(r).expect("some")).collect();
        if r.random_bool(0.3) {
            names.push(OTHERS.choose(r).expect("some"));
        }
        Side { battlefield: names.into_iter().map(|n| Card::Name(n.into())).collect(), ..Side::default() }
    };
    let (me, opp) = (side(r), side(r));
    Position::new(me, opp, vec![Do::PassTo("DeclareAttackers".into())])
}

/// `mtg_ai::combat`'s own way to put an attack right (it is private there).
fn attack_there(s: &GameState, want: &[(ObjectId, AttackTarget)]) -> Vec<(ObjectId, AttackTarget)> {
    let ask = |x: &[(ObjectId, AttackTarget)]| match complete_attacker_proposals(s, &[x.to_vec()], CombatTaxPosture::Refuse).pop() {
        Some(GameAction::DeclareAttackers { attacks, .. }) => attacks,
        _ => Vec::new(),
    };
    let mut got = ask(want);
    if got != want {
        for a in want {
            if got.iter().all(|g| g.0 != a.0) {
                let more = [got.clone(), vec![*a]].concat();
                if ask(&more) == more {
                    got = more;
                }
            }
        }
    }
    got
}

/// The same for blocks; those with too few blockers are dropped before (`Declaration`).
fn block_there(s: &GameState, me: u8, want: &[(ObjectId, ObjectId)]) -> Vec<(ObjectId, ObjectId)> {
    let ask = |x: &[(ObjectId, ObjectId)]| match complete_blocker_proposals(s, PlayerId(me), &[x.to_vec()], CombatTaxPosture::Refuse).pop() {
        Some(GameAction::DeclareBlockers { assignments }) => assignments,
        _ => Vec::new(),
    };
    let mut got = ask(want);
    if got != want {
        let mut attackers: Vec<ObjectId> = Vec::new();
        want.iter().for_each(|b| if !attackers.contains(&b.1) { attackers.push(b.1) });
        for a in attackers {
            let new: Vec<_> = want.iter().filter(|b| b.1 == a && !got.contains(b)).copied().collect();
            let more = [got.clone(), new.clone()].concat();
            if !new.is_empty() && ask(&more) == more {
                got = more;
            }
        }
    }
    got
}

/// Something must block, every block phase proposes comes to the least one, and yet another is
/// legal.
fn joins(l: &Layer) -> bool {
    let s = l.engine.state();
    let block = |wish: &[(Id, Id)]| match l.complete(&[], wish) {
        Ok(Move::Block(b)) => b,
        o => panic!("{o:?}"),
    };
    let least = block(&[]);
    let pairs: Vec<(Id, Id)> = from_aky::declare(l).asks.iter().flat_map(|(b, to)| to.iter().map(move |a| (*b, a.expect("an attacker")))).collect();
    let object = |id: Id| l.object(s, id).expect("a card");
    // The pairs of attackers that take one blocker, and every group for the others.
    let mut proposals: Vec<Vec<(Id, Id)>> = pairs.iter().map(|p| vec![*p]).collect();
    for a in pairs.iter().map(|p| p.1).collect::<std::collections::BTreeSet<_>>() {
        let by: Vec<(Id, Id)> = pairs.iter().filter(|p| p.1 == a).copied().collect();
        let n = eng::min_blockers(s, object(a));
        proposals.extend((0..1u32 << by.len()).filter(|m| n > 1 && m.count_ones() as usize == n).map(|m| by.iter().enumerate().filter(|(k, _)| m >> k & 1 == 1).map(|x| *x.1).collect()));
    }
    let legal = |p: &Vec<(Id, Id)>| {
        let p: Vec<_> = p.iter().map(|(b, a)| (object(*b), object(*a))).collect();
        eng::check_blockers(&l.engine, &p).is_ok() && eng::block_tax(s, &p) == 0 && p != least
    };
    !eng::block_demands(s).is_empty() && !proposals.iter().any(legal) && proposals.iter().any(|p| block(p) != least)
}

/// No creature can attack or block alone, nor all together, but two can.
fn only_two_together(l: &Layer) -> bool {
    let s = l.engine.state();
    let asks = from_aky::declare(l);
    let object = |id: Id| l.object(s, id).expect("a card");
    let you = Target::Player(s.opponent(s.active_player));
    let singles: Vec<(Id, Option<Id>)> = asks.asks.iter().flat_map(|(x, to)| to.iter().map(move |a| (*x, *a))).collect();
    let legal = |p: &[(Id, Option<Id>)]| {
        if asks.blocking {
            let p: Vec<_> = p.iter().map(|(b, a)| (object(*b), object(a.expect("an attacker")))).collect();
            eng::check_blockers(&l.engine, &p).is_ok() && eng::block_tax(s, &p) == 0
        } else {
            let p: Vec<_> = p.iter().map(|(x, a)| (object(*x), a.map_or(you, |a| Target::Object(object(a))))).collect();
            eng::check_attackers(&l.engine, &p).is_ok() && eng::attack_tax(s, &p) == 0
        }
    };
    let two = singles.iter().enumerate().flat_map(|(i, x)| singles[i + 1..].iter().map(move |y| [*x, *y])).filter(|p| p[0].0 != p[1].0);
    // (Two in front of one attacker that wants two are proposed by phase, too.)
    let new = |p: &[(Id, Option<Id>); 2]| legal(p) && !(asks.blocking && p[0].1 == p[1].1 && eng::min_blockers(s, object(p[0].1.expect("an attacker"))) == 2);
    singles.iter().all(|x| !legal(&[*x])) && two.into_iter().any(|p| new(&p))
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn a_declaration_is_put_right_as_on_phase() {
    let number = |k: &str, or: u64| std::env::var(k).map_or(or, |n| n.parse().expect("a number"));
    let one = std::env::var("BOARD").is_ok();
    let seeds = if one { let b = number("BOARD", 0); b..b + 1 } else { 0..number("BOARDS", 300) };
    let mut count: BTreeMap<String, u32> = BTreeMap::new();
    let mut wrong = Vec::new();
    for seed in seeds {
        let mut add = |k: String| *count.entry(k).or_default() += 1;
        let r = &mut ChaCha8Rng::seed_from_u64(seed);
        let p = board(r);
        let mut b = match Pair::new(p.clone()) {
            Ok(b) => b,
            Err(e) => {
                add(format!("not set up: {e}").chars().take(160).collect());
                continue;
            }
        };
        for _ in 0..12 {
            // Where no creature has a choice whoever steers the layer declares nothing (`AkyGame::advance`).
            let asks = |w: Waiting| matches!(w, Waiting::DeclareAttackers | Waiting::DeclareBlockers);
            while let Status::Ask(me) = b.here.settle(100_000) {
                if !asks(b.here.waiting()) || steps::start(&from_aky::view(&b.here, &p.deck(me))).is_some() {
                    break;
                }
                b.here.declare_nothing().unwrap_or_else(|e| panic!("board {seed}: {e}"));
                add("nothing to declare".into());
            }
            let q = match b.question() {
                Ok(Some(q)) => q,
                Ok(None) => break,
                Err(e) => {
                    let declares = matches!(b.there.waiting_for, WaitingFor::DeclareAttackers { .. } | WaitingFor::DeclareBlockers { .. });
                    if b.here.settle(100_000) != Status::Over(None) && !e.starts_with("one is over") && (declares || asks(b.here.waiting())) {
                        // phase proposes nothing, each pair, and as many as an attacker takes; what
                        // isn't legal by itself becomes the least block. It asks only if that
                        // makes two. Here one more creature that may join is a choice.
                        if !declares && b.here.waiting() == Waiting::DeclareBlockers && joins(&b.here) {
                            add("asked here alone: who may join those that must block".into());
                            break;
                        }
                        // Nor does phase propose two that can't alone (Mogg Flunkies).
                        if !declares && only_two_together(&b.here) {
                            add("asked here alone: two that can do nothing alone".into());
                            break;
                        }
                        let line = format!("asked on one side only: {:?} here, declares there {declares}: {e}", b.here.waiting());
                        let s = eng::shown(&b.here.engine);
                        let table: Vec<String> = s.battlefield.iter().map(|&o| format!("{}: {}{}", s.objects[o].controller.0, s.name_of(o), if s.combat.as_ref().is_some_and(|c| c.attacker(o).is_some()) { " attacks" } else { "" })).collect();
                        wrong.push(format!("board {seed}, {line}\n    {}", table.join("; ")));
                        add(line);
                    } else {
                        add(format!("parted: {e} ({:?} here)", b.here.waiting()));
                    }
                    break;
                }
            };
            let Some(d) = &q.ours.declare else {
                let Some(o) = q.options.first() else { break };
                if b.play(o).is_err() { break }
                continue;
            };
            let blocking = q.ours.ask.waiting == Waiting::DeclareBlockers;
            for k in 0..12 {
                // None, each now and then, all.
                let share = [0.0, 0.3, 0.6, 1.0][k % 4];
                let mut list: Vec<(Id, Option<Id>)> = d.asks.iter().filter_map(|(id, to)| r.random_bool(share).then(|| (*id, *to.choose(r).expect("someone")))).collect();
                let s = eng::shown(&b.here.engine);
                let id = |o| b.here.id(s, o).expect("a number").0;
                let there = |x: Id| ObjectId(x.0.into());
                let name = |x: u32| s.name_of(b.here.object(s, Id(x)).expect("a card")).to_string();
                let (ours, theirs): (Vec<(u32, Option<u32>)>, Vec<(u32, Option<u32>)>) = if blocking {
                    let all = list.clone();
                    let needed = |a: Id| eng::min_blockers(s, b.here.object(s, a).expect("an attacker"));
                    let wish: Vec<(Id, Id)> = list.iter().map(|(b, a)| (*b, a.expect("an attacker"))).collect();
                    list.retain(|x| all.iter().filter(|y| y.1 == x.1).count() >= needed(x.1.expect("an attacker")));
                    let ours = b.here.complete(&[], &wish).unwrap_or_else(|e| panic!("board {seed}: {e}"));
                    let Move::Block(l) = ours else { panic!("{ours:?}") };
                    let want: Vec<_> = list.iter().map(|(b, a)| (there(*b), there(a.expect("an attacker")))).collect();
                    (l.iter().map(|(b, a)| (id(*b), Some(id(*a)))).collect(), block_there(&b.there, q.me, &want).iter().map(|(b, a)| (b.0 as u32, Some(a.0 as u32))).collect())
                } else {
                    let ours = b.here.complete(&list, &[]).unwrap_or_else(|e| panic!("board {seed}: {e}"));
                    let Move::Attack(l) = ours else { panic!("{ours:?}") };
                    let want: Vec<_> = list.iter().map(|(a, at)| (there(*a), at.map_or(AttackTarget::Player(PlayerId(1 - q.me)), |t| AttackTarget::Planeswalker(there(t))))).collect();
                    let at = |t: &Target| if let Target::Object(o) = t { Some(id(*o)) } else { None };
                    let at_there = |t: &AttackTarget| if let AttackTarget::Planeswalker(o) = t { Some(o.0 as u32) } else { None };
                    (l.iter().map(|(a, t)| (id(*a), at(t))).collect(), attack_there(&b.there, &want).iter().map(|(a, t)| (a.0 as u32, at_there(t))).collect())
                };
                let sorted = |mut v: Vec<(u32, Option<u32>)>| { v.sort_unstable(); v };
                let (ours, theirs, wish) = (sorted(ours), sorted(theirs), sorted(list.iter().map(|(a, t)| (a.0, t.map(|t| t.0))).collect()));
                let what = if blocking { "block" } else { "attack" };
                add(format!("{what} {}", if theirs == wish { "as wished" } else { "put right" }));
                if ours != theirs {
                    let say = |v: &[(u32, Option<u32>)]| v.iter().map(|(a, t)| format!("{} {a}{}", name(*a), t.map(|t| format!(" > {} {t}", name(t))).unwrap_or_default())).collect::<Vec<_>>().join(", ");
                    add(format!("{what} DIFFERENT"));
                    let table: Vec<String> = s.battlefield.iter().map(|&o| format!("{}: {} {}", s.objects[o].controller.0, s.name_of(o), id(o))).collect();
                    wrong.push(format!("board {seed}, {what} [{}]\n    phase [{}]\n    here  [{}]\n    {}", say(&wish), say(&theirs), say(&ours), table.join("; ")));
                }
            }
            if let Err(e) = b.declare(&q, r) {
                add(format!("parted: {e}"));
                break;
            }
        }
    }
    count.iter().for_each(|(k, n)| println!("{n:7} {k}"));
    wrong.iter().take(if one { 100 } else { 12 }).for_each(|w| println!("{w}"));
    assert!(wrong.is_empty(), "{} declarations differ", wrong.len());
}
