//! Run Antikythera's own scenario tests, split over threads; count those that name a card of ours.
//! aky-scenarios SCENARIO_DIR CARDS.txt THREADS
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    let files = antikythera_scenario::find_files(std::path::Path::new(&a[0]));
    let ours: BTreeSet<String> = std::fs::read_to_string(&a[1]).unwrap().lines().filter_map(|l| l.split_once(' ')).map(|x| x.1.to_string()).collect();
    let next = AtomicUsize::new(0);
    // [all, skipped, failed] over every file, then over files naming one of our cards.
    let sum = Mutex::new(([0usize; 3], [0usize; 3], BTreeSet::<String>::new(), Vec::<String>::new()));
    std::thread::scope(|s| {
        for _ in 0..a[2].parse::<usize>().unwrap() {
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || loop {
                let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                let text = std::fs::read_to_string(f).unwrap_or_default();
                let named: Vec<&String> = ours.iter().filter(|c| text.contains(c.as_str())).collect();
                let r = antikythera_scenario::run_file(&pool, f);
                let mut t = sum.lock().unwrap();
                match r {
                    Ok(rs) => for r in rs {
                        let v = [1, usize::from(r.skipped.is_some()), usize::from(r.failure.is_some())];
                        for i in 0..3 {
                            t.0[i] += v[i];
                            if !named.is_empty() { t.1[i] += v[i]; }
                        }
                        if let Some(x) = &r.failure { t.3.push(format!("{}: {}: {}", f.display(), r.name, x.message)); }
                    },
                    Err(e) => t.3.push(e.to_string()),
                }
                t.2.extend(named.into_iter().cloned());
            }).unwrap();
        }
    });
    let t = sum.into_inner().unwrap();
    println!("all files {}: scenarios {} skipped {} failed {}", files.len(), t.0[0], t.0[1], t.0[2]);
    println!("files naming our cards: scenarios {} skipped {} failed {}; our cards named {} of {}", t.1[0], t.1[1], t.1[2], t.2.len(), ours.len());
    println!("never named: {:?}", ours.difference(&t.2).collect::<Vec<_>>());
    for x in t.3.iter().take(20) { println!("{x:.300}"); }
}
