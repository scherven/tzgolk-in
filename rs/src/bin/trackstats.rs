//! What do stored self-play games do with the research tracks?
//!
//!     trackstats [--fresh] [--split] DIR_OR_SHARD.tzr ...
//!
//! --split also asks, at the moment a level >= 2 was first seen, what each half
//! of the search's leaf value says on its own: the net that played those games
//! (data/net/ckpt/NAME for replay-NAME; it had not trained on them) and
//! eval::heuristic. --fresh skips games selfplay began from a --starts position.
//!
//! For each seat of each game: the last recorded level on every track, the
//! day Architecture 1, 2 and 3 were first seen, buildings owned and the final
//! margin (own score minus the mean of the other three). Associations, not
//! causes: seats that research may be seats that were doing well anyway.

use std::collections::HashMap;
use std::path::PathBuf;
use tzolkin::ids::*;
use std::sync::Arc;
use tzolkin::net::Net;
use tzolkin::phase::{Evaluator, HeuristicEvaluator};
use tzolkin::record::{read_record, NetBatch, read_shard, z_rel};

/// record.rs's O_ROOT_VALUE (private there).
const O_ROOT_VALUE: usize = 492;

#[derive(Clone)]
struct Last {
    day: u8,
    lv: [[u8; 4]; 4],
    builds: [u32; 4],
    scores: [i16; 4],
    /// [seat][track][level-1] first day seen
    first: [[[u8; 3]; 4]; 4],
    /// The same index: what the search expected for the seat just then.
    said: [[[f32; 3]; 4]; 4],
    /// --split: (net, heuristic) at the same moment.
    halves: [[[(f32, f32); 3]; 4]; 4],
}

fn main() {
    let mut files: Vec<PathBuf> = Vec::new();
    let split = std::env::args().any(|a| a == "--split");
    let fresh = std::env::args().any(|a| a == "--fresh");
    for a in std::env::args().skip(1).filter(|a| !a.starts_with("--")) {
        let p = PathBuf::from(a);
        if p.is_dir() {
            files.extend(std::fs::read_dir(&p).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "tzr")));
        } else {
            files.push(p);
        }
    }
    files.sort();
    assert!(!files.is_empty(), "usage: trackstats DIR_OR_SHARD.tzr ...");
    let names = ["Agriculture", "Extraction", "Architecture", "Theology"];
    let tracks = [Science::Agriculture, Science::Extraction, Science::Architecture, Science::Theology];
    let mut games: HashMap<(PathBuf, u64), Last> = HashMap::new();
    let mut nets: HashMap<String, Arc<NetBatch>> = HashMap::new();
    for f in &files {
        let net = split.then(|| {
            let dir = f.parent().unwrap().file_name().unwrap().to_string_lossy().to_string();
            let name = dir.strip_prefix("replay-").expect("--split needs replay-NAME directories").to_string();
            nets.entry(name.clone())
                .or_insert_with(|| {
                    let net = Net::load(format!("data/net/ckpt/{name}.safetensors")).expect("net");
                    Arc::new(NetBatch { net, label: name, blend: 0.0, repair: false })
                })
                .clone()
        });
        let (_, recs) = read_shard(f).expect("shard");
        for r in recs {
            // O_GAME_ID in record.rs. Ids repeat between directories.
            let id = u64::from_le_bytes(r[320..328].try_into().unwrap());
            // selfplay's START_GAME bit.
            if fresh && id >> 40 & 1 == 1 {
                continue;
            }
            let x = read_record(&r);
            let g = games.entry((f.parent().unwrap().to_path_buf(), id)).or_insert(Last { day: 0, lv: [[0; 4]; 4], builds: [0; 4], scores: x.scores, first: [[[255; 3]; 4]; 4], said: [[[0.0; 3]; 4]; 4], halves: [[[(0.0, 0.0); 3]; 4]; 4] });
            let f32_at = |o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
            for p in PlayerId::ALL {
                for (t, &s) in tracks.iter().enumerate() {
                    let l = (1..=3).filter(|&l| x.state.has_level(p, s, l)).count() as u8;
                    g.lv[p.idx()][t] = g.lv[p.idx()][t].max(l);
                    for k in 0..l as usize {
                        if x.state.day < g.first[p.idx()][t][k] {
                            g.first[p.idx()][t][k] = x.state.day;
                            if let Some(net) = net.as_ref().filter(|_| k >= 1) {
                                let v = net.evaluate(&x.state, x.phase, x.turn, 0).value[p.idx()];
                                let h = HeuristicEvaluator.evaluate(&x.state, x.phase, x.turn, 0).value[p.idx()];
                                g.halves[p.idx()][t][k] = (v, h);
                            }
                            g.said[p.idx()][t][k] = f32_at(O_ROOT_VALUE + p.idx() * 4);
                        }
                    }
                }
                g.builds[p.idx()] = g.builds[p.idx()].max(x.state.players[p.idx()].buildings.count_ones());
            }
            g.day = g.day.max(x.state.day);
        }
    }
    let n = games.len() as f64 * 4.0;
    let mean = games.values().flat_map(|g| g.scores).map(|s| s as f64).sum::<f64>() / n;
    println!("{} games, mean score {mean:.1}", games.len());
    println!("{:13} {:>5}  {:>8} {:>8} {:>9} {:>8} {:>6}", "track", "level", "share", "margin", "±95%", "day", "builds");
    for (t, name) in names.iter().enumerate() {
        for l in 0..=3u8 {
            let (mut m, mut b, mut d, mut dn) = (Vec::new(), 0u32, 0u32, 0u32);
            for g in games.values() {
                let tot: f64 = g.scores.iter().map(|&s| s as f64).sum();
                for p in 0..4 {
                    if g.lv[p][t] == l {
                        let s = g.scores[p] as f64;
                        m.push(s - (tot - s) / 3.0);
                        b += g.builds[p];
                        if l > 0 && g.first[p][t][l as usize - 1] < 255 {
                            d += g.first[p][t][l as usize - 1] as u32;
                            dn += 1;
                        }
                    }
                }
            }
            let k = m.len().max(1) as f64;
            let mu = m.iter().sum::<f64>() / k;
            let sd = (m.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / k).sqrt();
            println!("{:13} {l:>5}  {:>7.1}% {mu:>+8.2} {:>9.2} {:>8.1} {:>6.2}", if l == 0 { name } else { "" }, 100.0 * m.len() as f64 / n, 1.96 * sd / k.sqrt(), d as f64 / dn.max(1) as f64, b as f64 / k);
        }
    }

    println!("\nBy the day a level was first seen: share of seats, margin ±95%, buildings");
    let bins = [(0u8, 5u8), (6, 9), (10, 13), (14, 17), (18, 21), (22, 27)];
    for (t, name) in names.iter().enumerate() {
        for l in 1..=3usize {
            print!("{name:13} {l} ");
            for (a, b) in bins {
                let (mut m, mut bd) = (Vec::new(), 0u32);
                for g in games.values() {
                    let tot: f64 = g.scores.iter().map(|&s| s as f64).sum();
                    for p in 0..4 {
                        if (a..=b).contains(&g.first[p][t][l - 1]) {
                            let s = g.scores[p] as f64;
                            m.push(s - (tot - s) / 3.0);
                            bd += g.builds[p];
                        }
                    }
                }
                let k = m.len().max(1) as f64;
                let mu = m.iter().sum::<f64>() / k;
                let sd = (m.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / k).sqrt();
                print!("| d{a:>2}-{b:<2} n{:<6} {mu:>+6.1}±{:<4.1} {:>4.1} ", m.len(), 1.96 * sd / k.sqrt(), bd as f64 / k);
            }
            println!();
        }
    }

    println!("\nExpected vs actual when a level was first seen (tanh(margin vs table mean / 25)); gap > 0: the search undervalued it");
    for (t, name) in names.iter().enumerate() {
        for l in 1..=3usize {
            print!("{name:13} {l} ");
            for (a, b) in bins {
                let (mut e, mut z, mut d) = (0.0f64, 0.0f64, Vec::new());
                for g in games.values() {
                    let zr = z_rel(g.scores);
                    for p in 0..4 {
                        if (a..=b).contains(&g.first[p][t][l - 1]) {
                            let (x, y) = (g.said[p][t][l - 1] as f64, zr[p] as f64);
                            e += x;
                            z += y;
                            d.push(y - x);
                        }
                    }
                }
                let k = d.len().max(1) as f64;
                let mu = d.iter().sum::<f64>() / k;
                let sd = (d.iter().map(|x| (x - mu).powi(2)).sum::<f64>() / k).sqrt();
                print!("| d{a:>2}-{b:<2} n{:<6} {:>+6.3} {:>+6.3} gap {mu:>+6.3}±{:<5.3} ", d.len(), e / k, z / k, 1.96 * sd / k.sqrt());
            }
            println!();
        }
    }
    if !split {
        return;
    }
    println!("\nThe leaf value's two halves at that moment: net alone | hand-written evaluator | search | actual");
    for (t, name) in names.iter().enumerate() {
        for l in 2..=3usize {
            for (a, b) in bins {
                let (mut v, mut h, mut e, mut z, mut k) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
                for g in games.values() {
                    let zr = z_rel(g.scores);
                    for p in 0..4 {
                        if (a..=b).contains(&g.first[p][t][l - 1]) {
                            v += g.halves[p][t][l - 1].0 as f64;
                            h += g.halves[p][t][l - 1].1 as f64;
                            e += g.said[p][t][l - 1] as f64;
                            z += zr[p] as f64;
                            k += 1.0;
                        }
                    }
                }
                if k >= 30.0 {
                    println!("{name:13} {l} d{a:>2}-{b:<2} n{k:<6} {:>+6.3} | {:>+6.3} | {:>+6.3} | {:>+6.3}", v / k, h / k, e / k, z / k);
                }
            }
        }
    }
}
