//! selfplay commands (spec | collect | arena | replay-check | stats) for the play layer.
//! The format and data come from MTG_* environment variables (see `mtg_ai::ctx`).
//!
//! Scratch copy with an engine speed/equality harness:
//!   mtg-play perf --log A[,B..] [--every K] [--skip S] [--max N] [--reps R] [--threads T]
//!                 [--mode replay|rollout] [--hash 0|1|2] [--out FILE] [--steps GAME]
//! `--hash 0` measures (instructions, cycles, user time per repetition, start-up excluded);
//! 1 fingerprints every issued candidate list and net input; 2 also the whole
//! state and the filtered view as JSON.
#![recursion_limit = "1024"]

#[cfg(not(feature = "fastalloc"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "fastalloc")]
mod fastalloc {
    use std::alloc::{GlobalAlloc, Layout};
    use std::ffi::c_void;
    extern "C" {
        fn mi_malloc(size: usize) -> *mut c_void;
        fn mi_zalloc(size: usize) -> *mut c_void;
        fn mi_malloc_aligned(size: usize, align: usize) -> *mut c_void;
        fn mi_zalloc_aligned(size: usize, align: usize) -> *mut c_void;
        fn mi_realloc(p: *mut c_void, size: usize) -> *mut c_void;
        fn mi_realloc_aligned(p: *mut c_void, size: usize, align: usize) -> *mut c_void;
        fn mi_free(p: *mut c_void);
    }
    /// mimalloc through its plain entry points where they already guarantee
    /// the alignment (16 bytes, MI_MAX_ALIGN_SIZE, for sizes of at least that).
    pub struct Mi;
    #[inline(always)]
    fn plain(l: &Layout) -> bool {
        l.align() <= 8 || (l.align() <= 16 && l.size() >= l.align())
    }
    unsafe impl GlobalAlloc for Mi {
        #[inline]
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if plain(&l) { mi_malloc(l.size()) as *mut u8 } else { mi_malloc_aligned(l.size(), l.align()) as *mut u8 }
        }
        #[inline]
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            if plain(&l) { mi_zalloc(l.size()) as *mut u8 } else { mi_zalloc_aligned(l.size(), l.align()) as *mut u8 }
        }
        #[inline]
        unsafe fn dealloc(&self, p: *mut u8, _l: Layout) {
            mi_free(p as *mut c_void)
        }
        #[inline]
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            if l.align() <= 8 || (l.align() <= 16 && n >= l.align()) { mi_realloc(p as *mut c_void, n) as *mut u8 } else { mi_realloc_aligned(p as *mut c_void, n, l.align()) as *mut u8 }
        }
    }
    use mimalloc as _; // links the C library
}
#[cfg(feature = "fastalloc")]
#[global_allocator]
static GLOBAL: fastalloc::Mi = fastalloc::Mi;

mod perf {
    use mtg_ai::play::{meter, probe, PlayGame};
    use selfplay::cli::Args;
    use selfplay::game::Game;
    use selfplay::records::{read_game_log, LoggedGame};
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RUsage {
        uuid: [u8; 16],
        f: [u64; 60],
    }
    extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut RUsage) -> i32;
        fn getpid() -> i32;
    }
    /// (instructions, cycles, user ns, sys ns, P-core instructions, P-core cycles)
    fn usage() -> [f64; 6] {
        let mut r = RUsage { uuid: [0; 16], f: [0; 60] };
        unsafe { assert_eq!(proc_pid_rusage(getpid(), 6, &mut r), 0) };
        // rusage_info_v6 field indices after the uuid (sys/resource.h)
        let tick = 125.0 / 3.0; // mach ticks to ns on Apple silicon
        [r.f[29] as f64, r.f[30] as f64, r.f[0] as f64 * tick, r.f[1] as f64 * tick, r.f[38] as f64, r.f[39] as f64]
    }

    fn replay(lg: &LoggedGame) -> Result<PlayGame, String> {
        let mut g = PlayGame::new(lg.n_players, lg.deal);
        let mut legal = Vec::new();
        for (i, &a) in lg.actions.iter().enumerate() {
            if g.to_move().is_none() {
                return Err(format!("over before action {i}"));
            }
            legal.clear();
            g.legal(&mut legal);
            probe::offered(&g, &legal);
            if !legal.contains(&a) {
                return Err(format!("action {i} ({a}) is not legal"));
            }
            g.apply(a);
        }
        if g.to_move().is_some() {
            return Err("not over after the last action".into());
        }
        if g.scores() != lg.scores {
            return Err(format!("scores {:?}, logged {:?}", g.scores(), lg.scores));
        }
        Ok(g)
    }

    /// Search-like work: from every `at`-th offered decision, `worlds` sampled
    /// worlds are each played `depth` decisions ahead by the heuristic.
    fn rollout(lg: &LoggedGame, at: usize, worlds: usize, depth: usize) -> Result<(PlayGame, u64), String> {
        use rand08::SeedableRng;
        let mut g = PlayGame::new(lg.n_players, lg.deal);
        let mut legal = Vec::new();
        let mut sum = 0u64;
        for (i, &a) in lg.actions.iter().enumerate() {
            let Some(m) = g.to_move() else { return Err(format!("over before action {i}")) };
            if i % at == at / 2 {
                let mut rng = rand08::rngs::SmallRng::seed_from_u64(lg.deal ^ (i as u64) << 32);
                for _ in 0..worlds {
                    let mut w = g.determinize(m, &mut rng).clone();
                    for _ in 0..depth {
                        if w.to_move().is_none() {
                            break;
                        }
                        legal.clear();
                        w.legal(&mut legal);
                        probe::offered(&w, &legal);
                        let k = probe::heuristic_choice(&w, &legal);
                        sum = sum.wrapping_mul(31).wrapping_add(legal[k] as u64);
                        w.apply(legal[k]);
                    }
                    sum = sum.wrapping_mul(31).wrapping_add(w.phase() as u64);
                }
            }
            legal.clear();
            g.legal(&mut legal);
            if !legal.contains(&a) {
                return Err(format!("action {i} ({a}) is not legal"));
            }
            g.apply(a);
        }
        Ok((g, sum))
    }

    pub fn main(a: &Args) {
        let mut games: Vec<(String, LoggedGame)> = Vec::new();
        for f in a.req("log").split(',') {
            for (i, g) in read_game_log(std::path::Path::new(f), 0).unwrap_or_else(|e| selfplay::cli::die(&format!("{f}: {e}"))).into_iter().enumerate() {
                games.push((format!("{f}#{i}"), g));
            }
        }
        let games: Vec<(String, LoggedGame)> = games.into_iter().skip(a.num("skip", 0)).step_by(a.num("every", 1usize).max(1)).take(a.num("max", usize::MAX)).collect();
        let hash: u8 = a.num("hash", 0);
        let threads: usize = a.num("threads", 1);
        let mode = a.get("mode").unwrap_or("replay").to_string();
        let (at, worlds, depth) = (a.num("at", 8usize).max(1), a.num("worlds", 2usize), a.num("depth", 20usize));
        let run = |lg: &LoggedGame| -> Result<(PlayGame, u64), String> {
            if mode == "rollout" { rollout(lg, at, worlds, depth) } else { replay(lg).map(|g| (g, 0)) }
        };
        if let Some(i) = a.get("steps") {
            let i: usize = i.parse().unwrap();
            probe::start(hash.max(1), true);
            let r = run(&games[i].1);
            let t = probe::stop().unwrap();
            for s in t.steps.unwrap() {
                println!("{s}");
            }
            println!("{}: {:?}", games[i].0, r.map(|x| (x.0.scores(), x.1)));
            return;
        }
        if hash > 0 {
            let next = AtomicUsize::new(0);
            let out: Vec<Mutex<String>> = games.iter().map(|_| Mutex::new(String::new())).collect();
            let done = AtomicUsize::new(0);
            std::thread::scope(|sc| {
                for _ in 0..threads {
                    sc.spawn(|| loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= games.len() {
                            break;
                        }
                        probe::start(hash, false);
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&games[i].1)));
                        let t = probe::stop().unwrap();
                        let res = match r {
                            Ok(Ok((g, s))) => format!("ok {:?} final {:016x} refused {} sum {s:016x}", g.scores(), probe::final_state(&g), probe::refused(&g)),
                            Ok(Err(e)) => format!("ERR {e}"),
                            Err(_) => "PANIC".to_string(),
                        };
                        *out[i].lock().unwrap() = format!("{} deal {} cand {:016x} state {:016x} view {:016x} inputs {:016x} issued {} offered {} {res}",
                            games[i].0.rsplit('/').next().unwrap(), games[i].1.deal, t.cand, t.state, t.view, t.inputs, t.issued, t.offered);
                        let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                        if d % 200 == 0 {
                            eprintln!("{d}/{}", games.len());
                        }
                    });
                }
            });
            let mut w: Box<dyn Write> = match a.get("out") {
                Some(p) => Box::new(std::io::BufWriter::new(std::fs::File::create(p).unwrap())),
                None => Box::new(std::io::stdout().lock()),
            };
            for o in out {
                writeln!(w, "{}", o.into_inner().unwrap()).unwrap();
            }
            return;
        }
        // Timing: one thread, start-up and a warm-up game excluded.
        let _ = run(&games[0].1);
        if let Some(f) = a.get("focus") {
            // For a profiler: `--focus listing:N` or `--focus pass:N` repeats the pass-only work N extra times.
            let (kind, n) = f.split_once(':').expect("--focus listing:N | pass:N");
            meter::focus(if kind == "listing" { 1 } else { 2 }, n.parse().expect("N"));
        }
        if a.num("meter", 0) > 0 {
            let c0 = meter::counts();
            meter::start();
            let mut decisions = 0usize;
            for (name, lg) in &games {
                decisions += lg.actions.len();
                if let Err(e) = run(lg) {
                    eprintln!("{name}: {e}");
                }
            }
            let m = meter::stop();
            let c1 = meter::counts();
            let total = (c1[0] - c0[0]) as f64;
            println!("games {} decisions {decisions} total {:.3} Ginstr, {:.3} Gcycles ({:.0} kinstr per decision)", games.len(), total / 1e9, (c1[1] - c0[1]) as f64 / 1e9, total / decisions as f64 / 1e3);
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1[1]));
            for (k, [n, i, c]) in v {
                println!("{:5.1}% {n:8} calls {:9.1} kinstr {:9.1} kcycles each  {k}", 100.0 * i as f64 / total, i as f64 / n as f64 / 1e3, c as f64 / n as f64 / 1e3);
            }
            return;
        }
        let reps: usize = a.num("reps", 1);
        let mut err = 0;
        for r in 0..reps {
            let (u0, t0) = (usage(), std::time::Instant::now());
            let mut decisions = 0usize;
            for (name, lg) in &games {
                decisions += lg.actions.len();
                if let Err(e) = run(lg) {
                    err += 1;
                    if r == 0 {
                        eprintln!("{name}: {e}");
                    }
                }
            }
            let u1 = usage();
            let d: Vec<f64> = (0..6).map(|i| u1[i] - u0[i]).collect();
            println!(
                "{{\"games\": {}, \"decisions\": {decisions}, \"ginstr\": {:.4}, \"gcycles\": {:.4}, \"user_s\": {:.4}, \"sys_s\": {:.4}, \"p_ginstr\": {:.4}, \"p_gcycles\": {:.4}, \"wall_s\": {:.3}, \"errors\": {err}}}",
                games.len(), d[0] / 1e9, d[1] / 1e9, d[2] / 1e9, d[3] / 1e9, d[4] / 1e9, d[5] / 1e9, t0.elapsed().as_secs_f64()
            );
        }
    }
}

fn main() {
    // `stats` replays logged games: a game the wall-clock cap stopped is
    // replayed to its last logged action, so the cap must not fire earlier
    // on a busier machine (it then shows as "unfinished").
    let cmd = std::env::args().nth(1);
    if matches!(cmd.as_deref(), Some("stats" | "perf")) && std::env::var_os("MTG_MAX_GAME_SECS").is_none() {
        std::env::set_var("MTG_MAX_GAME_SECS", "1e9");
    }
    let _ = mtg_ai::ctx::ctx();
    if cmd.as_deref() == Some("perf") {
        let v: Vec<String> = std::env::args().skip(2).collect();
        return perf::main(&selfplay::cli::Args::parse(&v));
    }
    selfplay::cli::main::<mtg_ai::play::PlayGame>();
}
