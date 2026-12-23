//! Runs scenario files: scn-run THREADS PATH...   Every failure is printed; with under five files every scenario.
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}};
fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let n: usize = a.remove(0).parse().expect("scn-run THREADS PATH...");
    let pool = Arc::new(antikythera_dsl::builtin_pool());
    let files: Vec<_> = a.iter().flat_map(|p| { let p = std::path::Path::new(p); if p.is_file() { vec![p.to_path_buf()] } else { antikythera_scenario::find_files(p) } }).collect();
    let few = files.len() < 5;
    let next = AtomicUsize::new(0);
    let sum = Mutex::new([0usize; 3]);
    std::thread::scope(|s| for _ in 0..n {
        std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            match antikythera_scenario::run_file(&pool, f) {
                Ok(rs) => for r in rs {
                    let mut t = sum.lock().unwrap();
                    t[0] += 1; t[1] += usize::from(r.skipped.is_some()); t[2] += usize::from(r.failure.is_some());
                    if let Some(x) = &r.failure { println!("FAIL {}: {}: {:.900}", f.display(), r.name, x.message); }
                    else if few { println!("{} {}", if r.skipped.is_some() { "skip" } else { "ok  " }, r.name); }
                },
                Err(e) => println!("ERROR {}: {e}", f.display()),
            }
        }).unwrap();
    });
    println!("{} files: scenarios, skipped, failed {:?}", files.len(), sum.lock().unwrap());
}
