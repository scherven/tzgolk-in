//! Plays many games at once on one thread, batching every network decision
//! across games ("lanes"). Collection, the arena and evaluation all run
//! through here, so each policy gets exactly the same treatment everywhere.

use crate::game::{BotFn, Game, Spec};
use crate::nn::{softmax, Net, Scratch};
use crate::search::{search_seeded, SearchCfg, SearchResult};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// Something that chooses actions.
pub enum Policy<'a, G: Game> {
    /// The network's policy. `temp` 0 = argmax, else sample at that temperature.
    /// `bias`: per action id, added to the logits (log of a multiplier;
    /// -inf removes the action unless that would leave none).
    /// `style`: the net's style slot (0 = main).
    Net { net: &'a Net, temp: f32, bias: Option<&'a [f32]>, style: u8 },
    Bot(BotFn<G>),
    Random,
    /// Gumbel root search at turn-level decisions; the raw argmax policy
    /// for sub-decisions.
    Search { net: &'a Net, cfg: SearchCfg },
}

/// One game to play: its deal, and which policy (index into the policies
/// slice) sits in each absolute seat. Seats in `record` get training records.
#[derive(Clone, Debug)]
pub struct Setup {
    pub deal: u64,
    pub n_players: u8,
    pub seat_policy: Vec<u8>,
    /// Per absolute seat: how the game asks it (`Game::set_mode`).
    /// `cli::run_parallel` fills it in from the agents.
    pub modes: Vec<u8>,
    pub record: Vec<bool>,
    /// Per absolute seat: a forced plan (`Game::plan_moves`), 0 = none.
    /// Applies to net policies only.
    pub plan: Vec<u8>,
    /// Per absolute seat: from game phase P on (`Game::phase`), this seat is
    /// played by policy index I instead of `seat_policy`. None = never.
    pub switch: Vec<Option<(u32, u8)>>,
    /// Actions applied before play starts: the game begins at the position
    /// they reach (restarts from an archive). They are logged with the game,
    /// so logs still replay from the deal, and never recorded.
    pub prefix: Vec<u16>,
    /// Untrained window (from, to, temp) over the game's decision index
    /// (prefix included): those decisions, by every seat, are played at
    /// temperature `temp` (infinite = uniformly at random) and never recorded.
    pub explore: Option<(u32, u32, f32)>,
    /// Caller's tag, returned in the result.
    pub tag: u64,
}

impl Setup {
    /// A plain game: no plans, switches, prefix or explore window.
    pub fn new(deal: u64, n_players: u8, seat_policy: Vec<u8>, record: Vec<bool>, tag: u64) -> Setup {
        let n = n_players as usize;
        Setup { deal, n_players, seat_policy, modes: vec![0; n], record, plan: vec![0; n], switch: vec![None; n], prefix: Vec::new(), explore: None, tag }
    }
}

/// One training record: a decision by a recorded seat.
pub struct Record {
    pub obs: Vec<u8>,
    pub hidden: Vec<u8>,
    pub legal: Vec<u16>,
    /// Index into `legal` of the action taken.
    pub act: u16,
    /// Log-probability of that action under the policy that chose it.
    pub logp: f32,
    pub mover: u8,
    pub kind: u8,
    /// The game's baseline, per seat relative to the mover (score units).
    pub baseline: Vec<f32>,
    /// Sparse public / hidden ids (empty unless `spec.n_sparse > 0`).
    pub sparse: Vec<u32>,
    pub hsparse: Vec<u32>,
    /// Features of each legal action (empty unless `spec.d_action > 0`).
    pub afeat: Vec<u8>,
    /// A search's improved policy over the legal ids (the policy target for
    /// search-guided training); empty when the decision wasn't searched.
    pub target: Vec<f32>,
    /// The style slot the seat played in (0 = main).
    pub style: u8,
}

pub struct GameResult {
    pub setup: Setup,
    /// Every decision's action id, in order (replays the game with the deal).
    pub actions: Vec<u16>,
    pub scores: Vec<f32>,
    /// Per absolute seat, aux targets (spec.aux_names order).
    pub aux: Vec<Vec<f32>>,
    pub records: Vec<Record>,
    /// Decisions where a plan restricted the choice.
    pub forced: u32,
    /// The game's diagnostic lines (`Game::take_notes`).
    pub notes: Vec<String>,
}

struct Lane<G: Game> {
    g: G,
    setup: Setup,
    actions: Vec<u16>,
    records: Vec<Record>,
    legal: Vec<u16>,
    mover: u8,
    forced: u32,
    /// The game's own random streams, seeded from the run's seed and the
    /// game's deal and tag, so a game doesn't depend on the threads, the lanes
    /// or the other games. `rng` samples the policies' moves; `side` drives
    /// bots and search, so search settings never change which moves are sampled.
    rng: SmallRng,
    side: SmallRng,
}

/// The games of one run, shared by its threads: setups not started yet, and
/// games in progress that busy threads hand over once those run out (one long
/// game after another would otherwise leave threads idle at the end).
pub struct Pool<G: Game> {
    todo: Mutex<std::vec::IntoIter<Setup>>,
    spare: Mutex<Vec<Lane<G>>>,
    /// Games not finished yet, started or not.
    left: AtomicUsize,
    /// Threads waiting for a game.
    hungry: AtomicUsize,
    /// A thread died (a game panicked) and took its games with it, so waiting
    /// for `left` to reach 0 would never end.
    lost: AtomicBool,
    seed: u64,
}

/// Marks the pool when its thread unwinds.
struct Watch<'a>(&'a AtomicBool);

impl Drop for Watch<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.store(true, Ordering::Release);
        }
    }
}

impl<G: Game> Pool<G> {
    pub fn new(setups: Vec<Setup>, seed: u64) -> Pool<G> {
        Pool { left: AtomicUsize::new(setups.len()), todo: Mutex::new(setups.into_iter()), spare: Mutex::new(Vec::new()), hungry: AtomicUsize::new(0), lost: AtomicBool::new(false), seed }
    }

    fn take(&self) -> Option<Lane<G>> {
        if let Some(l) = self.spare.lock().unwrap().pop() {
            return Some(l);
        }
        let setup = self.todo.lock().unwrap().next()?;
        Some(start_lane(setup, self.seed))
    }

    /// Block until a game is handed over; None once every game is finished.
    fn wait(&self, stop: &dyn Fn() -> bool) -> Option<Lane<G>> {
        self.hungry.fetch_add(1, Ordering::Relaxed);
        let got = loop {
            if let Some(l) = self.take() {
                break Some(l);
            }
            if self.left.load(Ordering::Acquire) == 0 || self.lost.load(Ordering::Acquire) || stop() {
                break None;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        self.hungry.fetch_sub(1, Ordering::Relaxed);
        got
    }

    /// Hand games to waiting threads, one each, keeping at least one.
    fn share(&self, live: &mut Vec<Lane<G>>) {
        let want = self.hungry.load(Ordering::Relaxed);
        if want == 0 || live.len() < 2 {
            return;
        }
        let mut spare = self.spare.lock().unwrap();
        while live.len() > 1 && spare.len() < want {
            spare.push(live.pop().unwrap());
        }
    }
}

/// Play every setup of `pool` to the end with at most `lanes` games in flight
/// on this thread, calling `done` as each finishes. Several threads may work
/// on one pool. `stop` is polled between steps; when it returns true no new
/// games start and games in flight are dropped.
pub fn play<G: Game>(
    spec: &Spec,
    policies: &[Policy<G>],
    pool: &Pool<G>,
    lanes: usize,
    mut done: impl FnMut(GameResult),
    stop: &dyn Fn() -> bool,
) {
    let lanes = lanes.max(1);
    let _watch = Watch(&pool.lost);
    let mut live: Vec<Lane<G>> = Vec::new();
    let mut sc = Scratch::default();
    let (mut logits, mut value, mut probs) = (Vec::new(), Vec::new(), Vec::new());
    loop {
        if stop() {
            return;
        }
        // Refill lanes and advance every lane to its next decision.
        while live.len() < lanes {
            match pool.take() {
                Some(lane) => live.push(lane),
                None => break,
            }
        }
        if live.is_empty() {
            match pool.wait(stop) {
                Some(lane) => live.push(lane),
                None => return,
            }
        }
        pool.share(&mut live);
        let mut i = 0;
        while i < live.len() {
            match live[i].g.to_move() {
                Some(m) => {
                    let l = &mut live[i];
                    l.mover = m;
                    l.legal.clear();
                    l.g.legal(&mut l.legal);
                    debug_assert!(l.legal.len() >= 2, "to_move returned a forced decision");
                    i += 1;
                }
                None => {
                    let mut l = live.swap_remove(i);
                    let notes = l.g.take_notes();
                    let n = l.g.n_players() as usize;
                    let mut aux = vec![vec![0.0; spec.aux_names.len()]; n];
                    for (s, a) in aux.iter_mut().enumerate() {
                        l.g.aux(s as u8, a);
                    }
                    done(GameResult { scores: l.g.scores(), aux, setup: l.setup, actions: l.actions, records: l.records, forced: l.forced, notes });
                    pool.left.fetch_sub(1, Ordering::Release);
                    if let Some(lane) = pool.take() {
                        live.push(lane);
                    }
                }
            }
        }
        if live.is_empty() {
            continue;
        }
        // Decide, policy by policy.
        let mut choice: Vec<(usize, f32)> = vec![(0, 0.0); live.len()];
        let mut targets: Vec<Vec<f32>> = vec![Vec::new(); live.len()];
        let mut allowed: Vec<usize> = Vec::new();
        let mut forced_now = vec![false; live.len()];
        let mut style_now = vec![0u8; live.len()];
        // Explore windows: uniform ones are decided here, the rest by their
        // seat's policy at the window's temperature.
        let wild: Vec<Option<f32>> = live.iter().map(explore_temp).collect();
        for l in &live {
            assert!(seat_policy_now(l) < policies.len(), "seat {} has policy {} but only {} policies were given", l.mover, seat_policy_now(l), policies.len());
        }
        for k in 0..live.len() {
            if wild[k].is_some_and(|t| !t.is_finite() || !policies_net(policies, seat_policy_now(&live[k]))) {
                let n = live[k].legal.len();
                choice[k] = (live[k].rng.gen_range(0..n), -(n as f32).ln());
            }
        }
        for (pi, pol) in policies.iter().enumerate() {
            let idx: Vec<usize> = (0..live.len())
                .filter(|&k| seat_policy_now(&live[k]) == pi && !wild[k].is_some_and(|t| !t.is_finite() || !policies_net(policies, pi)))
                .collect();
            if idx.is_empty() {
                continue;
            }
            match pol {
                Policy::Net { net, temp, bias, style } => {
                    {
                        let gs: Vec<&G> = idx.iter().map(|&k| &live[k].g).collect();
                        let ls: Vec<&[u16]> = idx.iter().map(|&k| live[k].legal.as_slice()).collect();
                        net.evaluate_style(&gs, &ls, *style, &mut sc, &mut logits, &mut value);
                    }
                    let mut o = 0;
                    for &k in &idx {
                        style_now[k] = *style;
                        let Lane { g, setup, legal, rng, mover, .. } = &mut live[k];
                        let raw = &logits[o..o + legal.len()];
                        o += legal.len();
                        let biased: Vec<f32>;
                        let lg: &[f32] = match bias {
                            Some(b) => {
                                biased = raw.iter().zip(legal.iter()).map(|(&x, &a)| x + b[a as usize]).collect();
                                // Never remove every legal action.
                                if biased.iter().any(|x| x.is_finite()) { &biased } else { raw }
                            }
                            None => raw,
                        };
                        let temp = &wild[k].unwrap_or(*temp);
                        let t = if *temp > 0.0 { *temp } else { 1.0 };
                        softmax(lg, t, &mut probs);
                        // A forced plan narrows the choice to its moves; the seat
                        // picks among them by its own odds, and the record keeps
                        // the move's true probability, so PPO's advantage decides
                        // whether such moves become more likely.
                        let plan = setup.plan.get(*mover as usize).copied().unwrap_or(0);
                        allowed.clear();
                        if plan != 0 {
                            g.plan_moves(plan, legal, &mut allowed);
                        }
                        let j = if !allowed.is_empty() {
                            forced_now[k] = true;
                            let w: Vec<f32> = allowed.iter().map(|&i| probs[i].max(1e-12)).collect();
                            let t: f32 = w.iter().sum();
                            let pick = if *temp > 0.0 { sample(&w.iter().map(|x| x / t).collect::<Vec<_>>(), rng) } else { argmax(&w) };
                            allowed[pick]
                        } else if *temp > 0.0 {
                            sample(&probs, rng)
                        } else {
                            argmax(&probs)
                        };
                        choice[k] = (j, probs[j].max(1e-30).ln());
                    }
                }
                Policy::Bot(f) => {
                    for &k in &idx {
                        let l = &mut live[k];
                        choice[k] = (f(&l.g, &l.legal, &mut l.side), 0.0);
                    }
                }
                Policy::Search { net, cfg } if cfg.play_net => {
                    // Sample every move from the net (on-policy, true log-prob);
                    // search a share of the turn-level ones for their targets.
                    {
                        let gs: Vec<&G> = idx.iter().map(|&k| &live[k].g).collect();
                        let ls: Vec<&[u16]> = idx.iter().map(|&k| live[k].legal.as_slice()).collect();
                        net.evaluate(&gs, &ls, &mut sc, &mut logits, &mut value);
                    }
                    let mut o = 0;
                    for &k in &idx {
                        let n = live[k].legal.len();
                        softmax(&logits[o..o + n], 1.0, &mut probs);
                        o += n;
                        let j = sample(&probs, &mut live[k].rng);
                        choice[k] = (j, probs[j].max(1e-30).ln());
                    }
                    let mut roots: Vec<usize> = Vec::new();
                    for &k in &idx {
                        let l = &mut live[k];
                        if (cfg.all_kinds || l.g.decision_kind() == 0) && l.legal.len() > 1 && l.side.gen::<f32>() < cfg.frac {
                            roots.push(k);
                        }
                    }
                    for (k, res) in search_lanes(spec, net, &mut live, &roots, cfg, &mut sc) {
                        targets[k] = res.improved;
                    }
                }
                Policy::Search { net, cfg } => {
                    // A forced plan narrows the choice as for a net seat: pick
                    // among the plan's moves by the net's odds, no search.
                    let mut planned: Vec<(usize, Vec<usize>)> = Vec::new();
                    for &k in &idx {
                        let plan = live[k].setup.plan.get(live[k].mover as usize).copied().unwrap_or(0);
                        if plan != 0 {
                            allowed.clear();
                            live[k].g.plan_moves(plan, &live[k].legal, &mut allowed);
                            if !allowed.is_empty() {
                                planned.push((k, allowed.clone()));
                            }
                        }
                    }
                    if !planned.is_empty() {
                        {
                            let gs: Vec<&G> = planned.iter().map(|(k, _)| &live[*k].g).collect();
                            let ls: Vec<&[u16]> = planned.iter().map(|(k, _)| live[*k].legal.as_slice()).collect();
                            net.evaluate(&gs, &ls, &mut sc, &mut logits, &mut value);
                        }
                        let mut o = 0;
                        for (k, al) in &planned {
                            let n = live[*k].legal.len();
                            softmax(&logits[o..o + n], 1.0, &mut probs);
                            o += n;
                            let w: Vec<f32> = al.iter().map(|&i| probs[i].max(1e-12)).collect();
                            let t: f32 = w.iter().sum();
                            let j = al[sample(&w.iter().map(|x| x / t).collect::<Vec<_>>(), &mut live[*k].rng)];
                            choice[*k] = (j, probs[j].max(1e-30).ln());
                            forced_now[*k] = true;
                        }
                    }
                    let idx: Vec<usize> = idx.iter().copied().filter(|k| !planned.iter().any(|(p, _)| p == k)).collect();
                    let (roots, rest): (Vec<usize>, Vec<usize>) = idx.iter().partition(|&&k| cfg.all_kinds || live[k].g.decision_kind() == 0);
                    for (k, res) in search_lanes(spec, net, &mut live, &roots, cfg, &mut sc) {
                        choice[k] = (res.choice, res.improved[res.choice].max(1e-30).ln());
                        targets[k] = res.improved;
                    }
                    if !rest.is_empty() {
                        let gs: Vec<&G> = rest.iter().map(|&k| &live[k].g).collect();
                        let ls: Vec<&[u16]> = rest.iter().map(|&k| live[k].legal.as_slice()).collect();
                        net.evaluate(&gs, &ls, &mut sc, &mut logits, &mut value);
                        let mut o = 0;
                        for (r, &k) in rest.iter().enumerate() {
                            choice[k] = (argmax(&logits[o..o + ls[r].len()]), 0.0);
                            o += ls[r].len();
                        }
                    }
                }
                Policy::Random => {
                    for &k in &idx {
                        let n = live[k].legal.len();
                        choice[k] = (live[k].rng.gen_range(0..n), -(n as f32).ln());
                    }
                }
            }
        }
        for (k, l) in live.iter_mut().enumerate() {
            let (j, logp) = choice[k];
            l.forced += forced_now[k] as u32;
            let a = l.legal[j];
            let recorded = l.setup.record[l.mover as usize] && wild[k].is_none();
            if recorded {
                let n = l.g.n_players() as usize;
                let mut o = vec![0u8; spec.d_obs];
                l.g.encode(&mut o);
                let mut h = vec![0u8; spec.d_hidden];
                l.g.encode_hidden(&mut h);
                let mut base_abs = vec![0.0f32; n];
                l.g.baseline(&mut base_abs);
                let mut baseline = vec![0.0f32; spec.max_players];
                for r in 0..n {
                    baseline[r] = base_abs[(l.mover as usize + r) % n];
                }
                let (mut sparse, mut hsparse, mut afeat) = (Vec::new(), Vec::new(), Vec::new());
                if spec.n_sparse > 0 {
                    l.g.encode_sparse(&mut sparse);
                    l.g.encode_hidden_sparse(&mut hsparse);
                }
                if spec.d_action > 0 {
                    afeat.resize(l.legal.len() * spec.d_action, 0);
                    l.g.action_features(&l.legal, &mut afeat);
                }
                let target = std::mem::take(&mut targets[k]);
                l.records.push(Record { obs: o, hidden: h, legal: l.legal.clone(), act: j as u16, logp, mover: l.mover, kind: l.g.decision_kind(), baseline, sparse, hsparse, afeat, target, style: style_now[k] });
            }
            l.actions.push(a);
            l.g.apply(a);
            if recorded && l.g.last_refused() {
                // The game struck the action; the seat decides again.
                l.records.pop();
            }
        }
    }
}

/// Search the current decisions of lanes `roots`, each with its own seed.
fn search_lanes<G: Game>(spec: &Spec, net: &Net, live: &mut [Lane<G>], roots: &[usize], cfg: &SearchCfg, sc: &mut Scratch) -> Vec<(usize, SearchResult)> {
    if roots.is_empty() {
        return Vec::new();
    }
    let seeds: Vec<u64> = roots.iter().map(|&k| live[k].side.gen()).collect();
    let gs: Vec<&G> = roots.iter().map(|&k| &live[k].g).collect();
    let ls: Vec<&[u16]> = roots.iter().map(|&k| live[k].legal.as_slice()).collect();
    let res = search_seeded(spec, net, &gs, &ls, cfg, &seeds, sc);
    roots.iter().copied().zip(res).collect()
}

/// A new lane at the setup's start: the deal, then its prefix (a prefix that
/// doesn't replay is dropped with a warning, and the game starts fresh).
fn start_lane<G: Game>(mut setup: Setup, seed: u64) -> Lane<G> {
    let fresh = |setup: &Setup| {
        let mut g = G::new(setup.n_players, setup.deal);
        for (s, &m) in setup.modes.iter().enumerate() {
            g.set_mode(s as u8, m);
        }
        g
    };
    let mut g = fresh(&setup);
    let mut legal = Vec::new();
    for (i, &a) in setup.prefix.iter().enumerate() {
        legal.clear();
        if g.to_move().is_some() {
            g.legal(&mut legal);
        }
        if !legal.contains(&a) {
            eprintln!("warning: start prefix of deal {} breaks at action {i}; playing the deal from the start", setup.deal);
            setup.prefix.clear();
            g = fresh(&setup);
            break;
        }
        g.apply(a);
    }
    let actions = setup.prefix.clone();
    // splitmix-style mixing: nearby seeds, deals and tags give unrelated streams.
    let mix = |x: u64| {
        let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    };
    let own = mix(mix(mix(seed.wrapping_add(0x9e37_79b9_7f4a_7c15)) ^ setup.deal) ^ setup.tag);
    let (rng, side) = (SmallRng::seed_from_u64(own), SmallRng::seed_from_u64(mix(own ^ 0x5bd1_e995)));
    Lane { g, setup, actions, records: Vec::new(), legal: Vec::new(), mover: 0, forced: 0, rng, side }
}

/// The explore window's temperature if this lane's next decision is in it.
fn explore_temp<G: Game>(l: &Lane<G>) -> Option<f32> {
    let d = l.actions.len() as u32;
    l.setup.explore.filter(|&(a, b, _)| d >= a && d < b).map(|e| e.2)
}

fn policies_net<G: Game>(policies: &[Policy<G>], pi: usize) -> bool {
    matches!(policies.get(pi), Some(Policy::Net { .. }))
}

/// The policy index playing this lane's mover right now (`Setup::switch`).
fn seat_policy_now<G: Game>(l: &Lane<G>) -> usize {
    let m = l.mover as usize;
    match l.setup.switch.get(m).copied().flatten() {
        Some((phase, pi)) if l.g.phase() >= phase => pi as usize,
        _ => l.setup.seat_policy[m] as usize,
    }
}

fn sample<R: Rng>(p: &[f32], rng: &mut R) -> usize {
    let mut x: f32 = rng.gen();
    for (i, &q) in p.iter().enumerate() {
        if x < q {
            return i;
        }
        x -= q;
    }
    p.len() - 1
}

fn argmax(p: &[f32]) -> usize {
    let mut b = 0;
    for i in 1..p.len() {
        if p[i] > p[b] {
            b = i;
        }
    }
    b
}

/// Replay a game from its deal and recorded actions (every seat in mode 0;
/// for a logged game use `replay_from(log.start(), &log.actions)`).
pub fn replay<G: Game>(n_players: u8, deal: u64, actions: &[u16]) -> Result<G, String> {
    replay_from(G::new(n_players, deal), actions)
}

/// Play `actions` from the start of `g`; the game must then be over.
pub fn replay_from<G: Game>(mut g: G, actions: &[u16]) -> Result<G, String> {
    let mut legal = Vec::new();
    for (i, &a) in actions.iter().enumerate() {
        if g.to_move().is_none() {
            return Err(format!("game over before action {i}"));
        }
        legal.clear();
        g.legal(&mut legal);
        if !legal.contains(&a) {
            return Err(format!("action {i} ({a}) is not legal"));
        }
        g.apply(a);
    }
    if g.to_move().is_some() {
        return Err("game not over after the last action".into());
    }
    Ok(g)
}
