//! Survey: decisions whose prompt or step labels fall back to Debug text.
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::collections::BTreeMap;
use wingspan::engine::{self, Node};
use wingspan::ui::describe as d;

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(3000);
    let sets = wingspan::agent::parse_sets("all").unwrap();
    let mut prompts: BTreeMap<String, (u32, String)> = BTreeMap::new();
    let mut labels: BTreeMap<String, (u32, String)> = BTreeMap::new();
    for g in 0..games {
        let mut rng = SmallRng::seed_from_u64(g);
        let mut s = engine::new_game(wingspan::agent::game_config(2 + (g % 4) as u8, sets));
        loop {
            match engine::node(&s) {
                Node::Terminal => break,
                Node::Chance => {
                    let o = engine::sample_chance(&s, &mut rng);
                    engine::apply_chance(&mut s, o);
                }
                Node::Decision(m) => {
                    let ls = engine::legal_steps(&s);
                    let f = *s.stack.top().unwrap();
                    let dbg = format!("{f:?}");
                    let kind: String = dbg.split(|c: char| c == ' ' || c == '{' || c == '(').take(if dbg.starts_with("Power(Promo") || dbg.starts_with("Power(") { 3 } else { 1 }).collect::<Vec<_>>().join(" ");
                    let p = d::prompt(&s);
                    if p.contains("{ ") || p == dbg || p.contains("Power(") || p.contains("Promo(") || p.contains("Hum(") {
                        prompts.entry(kind.clone()).or_insert((0, p.clone())).0 += 1;
                    }
                    for &st in &ls {
                        let l = d::step_label(&s, m, st);
                        let sd = format!("{st:?}");
                        if l == sd || l.contains('(') && l.contains(')') && l.contains(&sd) || l == "Yes" || l == "No" || l == "Stop / skip" {
                            labels.entry(format!("{kind} :: {}", sd.split('(').next().unwrap())).or_insert((0, format!("{l}  [{dbg}]"))).0 += 1;
                        }
                    }
                    engine::apply_step(&mut s, ls[rng.gen_range(0..ls.len())]);
                }
            }
        }
    }
    println!("== prompts falling back ({})", prompts.len());
    for (k, (n, ex)) in &prompts { println!("{n:7}  {k}  ->  {}", &ex[..ex.len().min(160)]); }
    println!("== step labels generic ({})", labels.len());
    for (k, (n, ex)) in &labels { println!("{n:7}  {k}  ->  {}", &ex[..ex.len().min(200)]); }
}
