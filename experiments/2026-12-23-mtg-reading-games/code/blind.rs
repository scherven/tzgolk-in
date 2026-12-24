//! Counts, over a net's games against itself, what the net is asked without being
//! shown: targets of what is on the stack, who wears an Aura or Equipment, which card
//! a yes or no question comes from; and decisions without content.
//!
//! `blind NET FIRST_DEAL GAMES [EVERY]`: temperature 1. One line of JSON at the end; a line of
//! progress per EVERY games, so a stopped run loses nothing but the rest.

use std::collections::{BTreeMap, HashSet};

use antikythera_core::state::{ObjKind, Target};
use mtg_aky::act::Act;
use mtg_aky::eng;
use mtg_aky::game::AkyGame;
use mtg_aky::view::{Types, Zone};
use mtg_aky::waiting::Waiting;
use rand08::rngs::SmallRng;
use rand08::{Rng, SeedableRng};
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::Game;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    std::thread::Builder::new().stack_size(256 << 20).spawn(run).expect("a thread").join().expect("no panic");
}

fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let net = Net::load_for::<AkyGame>(&args[0], &AkyGame::spec()).expect("a net");
    let (first, games): (u64, u64) = (args[1].parse().expect("a deal"), args[2].parse().expect("a number"));
    let every: u64 = args.get(3).map_or(100, |x| x.parse().expect("a number"));
    let (mut sc, mut logits, mut value, mut p) = (Scratch::default(), Vec::new(), Vec::new(), Vec::new());
    let mut n: BTreeMap<String, f64> = BTreeMap::new();
    let mut in_games: BTreeMap<String, HashSet<u64>> = BTreeMap::new();
    for deal in first..first + games {
        let mut g = AkyGame::new(2, deal);
        (0..2).for_each(|s| g.set_mode(s, net.mode));
        let mut rng = SmallRng::seed_from_u64(deal ^ 0xF00D);
        let mut last_asked: [Option<String>; 2] = [None, None];
        while let Some(seat) = g.to_move() {
            let v = g.decision().view.clone();
            let mut count = |what: String, x: f64| {
                *n.entry(what.clone()).or_default() += x;
                in_games.entry(what).or_default().insert(deal);
            };
            let kind = v.ask.waiting.name().to_string();
            let mut legal = Vec::new();
            g.legal(&mut legal);
            net.evaluate::<AkyGame>(&[&g], &[&legal], &mut sc, &mut logits, &mut value);
            p.clear();
            softmax(&logits, 1.0, &mut p);
            let mut r = rng.gen::<f32>();
            let pick = p.iter().position(|x| { r -= x; r < 0.0 }).unwrap_or(p.len() - 1);
            let entropy: f32 = p.iter().map(|x| if *x > 0.0 { -x * x.ln() } else { 0.0 }).sum();
            let d = g.decision();
            let acts = &d.view.options;
            let picked = d.index_of(legal[pick]).expect("legal");
            count("decisions".into(), 1.0);
            count(format!("kind {kind}"), 1.0);

            // What an opposing spell or ability is aimed at, as the engine knows it.
            let (aims, worn, asker) = g.with_layer(|l| {
                let s = eng::shown(&l.engine);
                let done = eng::resolving(&l.engine);
                let aims: Vec<(bool, bool, usize)> = s.stack.iter().filter(|id| Some(**id) != done).map(|&id| {
                    let o = &s.objects[id];
                    let ability = o.kind == ObjKind::Ability;
                    let objects = o.targets.iter().filter(|t| matches!(t, Target::Object(x) if s.objects.get(*x).is_some())).count();
                    (o.controller.0 != v.me, ability, objects)
                }).collect();
                let worn = s.battlefield.iter().filter_map(|&id| s.objects[id].attached_to).filter(|h| s.objects.get(*h).is_some()).count();
                let asker = done.map(|id| s.objects[id].kind == ObjKind::Ability);
                (aims, worn, asker)
            });
            let mine = v.permanents(v.me).filter(|o| !o.is(Types::LAND) || o.is_creature()).count();
            let theirs = v.permanents(v.opp()).filter(|o| !o.is(Types::LAND) || o.is_creature()).count();
            if v.ask.waiting == Waiting::Priority {
                count(format!("priority {} {:?}", if v.my_turn() { "mine" } else { "theirs" }, v.step), 1.0);
                if let Some(&(opposing, _, objects)) = aims.last() {
                    if opposing {
                        count("answer: a choice with an opposing thing on top".into(), 1.0);
                        if objects > 0 {
                            count("answer: it has a card as target".into(), 1.0);
                            if mine + theirs > 1 {
                                count("answer: it has a card as target, and there is more than one it could be".into(), 1.0);
                                if !matches!(acts[picked], Act::Pass) {
                                    count("answer: and the net does something".into(), 1.0);
                                }
                                count("answer: and the entropy".into(), entropy.into());
                            }
                        }
                    }
                }
                if !matches!(acts[picked], Act::Pass | Act::PlayLand(_)) {
                    count(format!("does something {} {:?}{}", if v.my_turn() { "mine" } else { "theirs" }, v.step, if v.stack.is_empty() { "" } else { " in answer" }), 1.0);
                }
                // The same question again: nothing has changed but the step.
                let same = format!("{:?}{:?}{:?}{:?}{:?}", v.objs, v.stack, v.players, acts, v.turn);
                if last_asked[seat as usize].as_ref() == Some(&same) {
                    count("asked again with nothing changed but the step".into(), 1.0);
                }
                last_asked[seat as usize] = Some(same);
                let texts: Vec<String> = (0..acts.len()).map(|i| mtg_aky::words::option(d, i)).collect();
                if texts.iter().enumerate().any(|(i, t)| texts[..i].contains(t)) {
                    count("options that read the same".into(), 1.0);
                }
                let any: HashSet<&String> = texts.iter().collect();
                if any.len() == 2 && acts.contains(&Act::Pass) {
                    count("pass or one single thing".into(), 1.0);
                }
            } else if v.declare.is_none() && !matches!(kind.as_str(), "MulliganDecision" | "TargetSelection") {
                let named = acts.iter().any(|a| !a.named().is_empty());
                if let Some(ability) = asker {
                    let on_board = if ability { "ability" } else { "spell" };
                    count(format!("source not shown ({on_board}) {kind}{}", if named { "" } else { ", and no card named" }), 1.0);
                    count(format!("source not shown, all{}", if named { "" } else { ", no card named" }), 1.0);
                    if !named {
                        count("source not shown, no card named: entropy".into(), entropy.into());
                    }
                }
            }
            if let (Waiting::OrderTriggers, Some(Act::OrderTriggers(_))) = (v.ask.waiting, acts.first()) {
                count("order of triggers".into(), 1.0);
            }
            if worn > 0 {
                count("something is attached".into(), 1.0);
                if v.creatures(v.me).len().max(v.creatures(v.opp()).len()) > 1 {
                    count("something is attached, a side with two creatures".into(), 1.0);
                }
            }
            if v.creatures(v.me).len().max(v.creatures(v.opp()).len()) > 12 {
                count("more than 12 creatures on a side".into(), 1.0);
            }
            let special = v.objs.iter().filter(|o| o.zone == Zone::Battlefield && o.is_creature()).filter(|o| o.keys.0 >> 8 & 0b111 != 0).count();
            if special > 0 {
                count("a creature with menace, defender or indestructible".into(), 1.0);
            }
            g.apply(legal[pick]);
        }
        let k = deal + 1 - first;
        if k % every == 0 || k == games {
            let per: BTreeMap<&String, [f64; 2]> = n.iter().map(|(w, x)| (w, [x / k as f64, in_games[w].len() as f64 / k as f64])).collect();
            println!("{}", serde_json::to_string(&(k, per)).expect("json"));
        }
    }
}
