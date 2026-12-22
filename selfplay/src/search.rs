//! Gumbel root search at turn-level decisions (kind 0), for any `Game`.
//!
//! Following Danihelka et al., "Policy improvement by planning with Gumbel"
//! (ICLR 2022), at the root only:
//! 1. Draw k candidates without replacement by Gumbel-top-k on the policy
//!    logits (g + logit).
//! 2. Sequential halving: split `sims` simulations over log2(k) phases. Each
//!    phase gives every remaining candidate an equal share, then keeps the
//!    better half by g + logit + sigma(q).
//! 3. Play the survivor with the best g + logit + sigma(q).
//!
//! The improved policy softmax(logit + sigma(completed q)) is also returned,
//! as a target for expert iteration.
//!
//! One simulation of candidate `a` for mover `p`:
//! - Sample a world consistent with p's information (`determinize`, which
//!   also redraws the future cards).
//! - Play `a`, then play forward with the network's argmax policy for every
//!   seat, until p's next turn-level decision or the end of the game.
//! - Score the leaf with the value head from p's view, or with the exact
//!   final scores.
//!
//! q = p's predicted margin (own score minus the mean of the others), in
//! score units. Hidden information is handled by sampling worlds; there is
//! no tree below the root. Deeper trees are a later option if this shows
//! search pays.
//!
//! Every simulation of every lane in flight is batched through the network
//! together (`search_batch`).
//!
//! Measured on Brass 2p (pilot-b, iteration 2600; 2026-12-09). Margins are
//! VP per game over 200–300 paired deals.
//! - With the paper's min-max q normalisation, search *lost* 8.6 VP to its
//!   own raw policy: it stretches any gap, noise included, to the full
//!   range. Scaled by score_scale instead (the default now), a 1-turn
//!   lookahead is neutral (+0.2). The value head is too noisy to separate
//!   candidates one turn ahead: its error is about 10 VP against a 13 VP
//!   spread of outcomes.
//! - Deeper is better: 4 turns gives +8.9, 10 turns +14.1, and the game end
//!   +15.9 against the raw policy.
//! - Against its own net, search knows exactly how the opponent plays, so
//!   those gains are inflated. Against a net it can't predict (pilot-a):
//!   - the raw policy scores +8.1;
//!   - 10 turns scores +14.5, a real gain of about +6;
//!   - to the end scores +5.4, a loss.
//!   Evaluate search against a *different* opponent.
//!
//! The defaults (16 sims, k = 4, 10 turns) are the best setting measured.

use crate::game::{Game, Spec};
use crate::nn::{Net, Scratch};
use rand::rngs::SmallRng;
use rand::Rng;

#[derive(Clone, Copy, Debug)]
pub struct SearchCfg {
    pub sims: usize,
    pub k: usize,
    /// sigma(q) = (c_visit + max visits) * c_scale * q_norm (paper: 50, 1.0).
    pub c_visit: f32,
    pub c_scale: f32,
    /// Cap on decisions played inside one simulation (safety).
    pub max_depth: usize,
    /// How q enters sigma: q / norm_scale (score units), so a gap counts by
    /// its size; 0 = the game's score_scale. < 0 = the paper's min-max over
    /// the root's visited q, which always stretches the best and worst to
    /// [0, 1] however small the gap: with noisy q (hidden information, a
    /// weak value head) it amplifies noise, and measured on Brass it made
    /// search lose 8.6 VP to the raw policy.
    pub norm_scale: f32,
    /// Common random numbers: all candidates of a root are simulated in the
    /// same sampled worlds, so their q differ by the action, not the luck.
    pub same_worlds: bool,
    /// Play every simulation to the end of the game (exact scores) instead
    /// of stopping at the mover's next turn and using the value head.
    pub to_end: bool,
    /// Without `to_end`: stop at the mover's `turns`-th next turn-level
    /// decision (1 = the very next) and use the value head there.
    pub turns: u32,
    /// `ahead=N` (> 0): stop at the mover's first decision at least N phases of
    /// the game later (`Game::phase`; MTG: game turns) and use the value head
    /// there. Overrides `turns` and `end`.
    pub ahead: u32,
    /// Search every decision, not just turn-level ones (kind 0). Sub-decisions
    /// are otherwise played by the net's argmax.
    pub all_kinds: bool,
    /// `play=net`: the move is sampled from the net (temperature 1, true
    /// log-prob), so the collected games stay on-policy for PPO; the search
    /// only records its improved policy as an auxiliary target.
    pub play_net: bool,
    /// With `play_net`: the share of turn-level decisions that are searched.
    pub frac: f32,
    /// Which move to play. 0: the search's own pick (Gumbel noise included).
    /// `pick=target` (1): the improved policy's argmax over all legal moves,
    /// i.e. the training target. `pick=visited` (2): the same score, but only
    /// among simulated moves.
    pub pick: u8,
    /// `seed=N` (> 0): other search randomness for the same collect seed. With
    /// `play=net` the games stay identical, so runs that differ only in this
    /// (or in sims, k...) search the same positions.
    pub seed: u64,
}

impl Default for SearchCfg {
    fn default() -> Self {
        SearchCfg { sims: 16, k: 4, c_visit: 50.0, c_scale: 1.0, max_depth: 1000, norm_scale: 0.0, same_worlds: false, to_end: false, turns: 10, ahead: 0, all_kinds: false, play_net: false, frac: 1.0, pick: 0, seed: 0 }
    }
}

impl SearchCfg {
    /// Parse `SIMS[,K]` or `key=value,...` (keys: sims, k, cv, cs, norm,
    /// same, end, turns, ahead...), on top of the defaults.
    pub fn parse(s: &str) -> Result<SearchCfg, String> {
        let mut c = SearchCfg::default();
        for (i, part) in s.split(',').filter(|p| !p.is_empty()).enumerate() {
            let (k, v) = match part.split_once('=') {
                Some(kv) => kv,
                None => (if i == 0 { "sims" } else { "k" }, part),
            };
            let bad = || format!("bad search option {part:?}");
            match k {
                "sims" => c.sims = v.parse().map_err(|_| bad())?,
                "k" => c.k = v.parse().map_err(|_| bad())?,
                "cv" => c.c_visit = v.parse().map_err(|_| bad())?,
                "cs" => c.c_scale = v.parse().map_err(|_| bad())?,
                "norm" => c.norm_scale = v.parse().map_err(|_| bad())?,
                "same" => c.same_worlds = v == "1",
                "end" => c.to_end = v == "1",
                "turns" => c.turns = v.parse().map_err(|_| bad())?,
                "ahead" => c.ahead = v.parse().map_err(|_| bad())?,
                "all" => c.all_kinds = v == "1",
                "play" => c.play_net = match v { "net" => true, "search" => false, _ => return Err(bad()) },
                "pick" => c.pick = match v { "search" => 0, "target" => 1, "visited" => 2, _ => return Err(bad()) },
                "seed" => c.seed = v.parse().map_err(|_| bad())?,
                "frac" => c.frac = v.parse().map_err(|_| bad())?,
                _ => return Err(bad()),
            }
        }
        Ok(c)
    }
}

/// The outcome of one root search.
#[derive(Clone, Debug)]
pub struct SearchResult {
    /// Index into the legal ids of the action to play.
    pub choice: usize,
    /// Improved policy over the legal ids (expert-iteration target).
    pub improved: Vec<f32>,
    /// Mean q per legal id (NaN = not visited), score units.
    pub q: Vec<f32>,
    pub visits: Vec<u32>,
    /// The root's value estimate for p (margin, score units).
    pub root_value: f32,
}

struct Root {
    p: u8,
    legal: Vec<u16>,
    logits: Vec<f32>,
    gumbel: Vec<f32>,
    cands: Vec<usize>,
    qsum: Vec<f64>,
    visits: Vec<u32>,
    root_value: f32,
    score_scale: f32,
    phase: u32,
}

fn margin(v: &[f32], n: usize) -> f32 {
    if n < 2 {
        return 0.0;
    }
    let others: f32 = v[1..n].iter().sum();
    v[0] - others / (n - 1) as f32
}

/// The network's value for seat `p` of `g` (which must be at p's decision),
/// as p's margin: from one forward row of `value` (relative seats).
fn value_margin<G: Game>(net: &Net, g: &G, row: &[f32]) -> f32 {
    let n = g.n_players() as usize;
    let mut v = row[..n].to_vec();
    if net.residual {
        let mut base = vec![0.0f32; n];
        g.baseline(&mut base);
        let p = g.mover().unwrap_or(0) as usize;
        for r in 0..n {
            v[r] += base[(p + r) % n];
        }
    }
    margin(&v, n)
}

fn exact_margin(scores: &[f32], p: usize) -> f32 {
    let n = scores.len();
    let others: f32 = scores.iter().enumerate().filter(|&(i, _)| i != p).map(|(_, &s)| s).sum();
    scores[p] - others / (n - 1) as f32
}

fn sigma(cfg: &SearchCfg, q_norm: f32, max_visits: u32) -> f32 {
    (cfg.c_visit + max_visits as f32) * cfg.c_scale * q_norm
}

/// A world consistent with what seat `p` of `g` knows, in which `net` is asked
/// for every seat's decisions, each the way it was trained to be.
pub fn imagined<G: Game>(net: &Net, g: &G, p: u8, rng: &mut SmallRng) -> G {
    let mut w = g.determinize(p, rng);
    for s in 0..w.n_players() {
        w.set_mode(s, net.mode);
    }
    w
}

/// Search the root decision of each game in `games` (each must be at a
/// decision, i.e. `to_move` already returned Some). Batched across games.
pub fn search_batch<G: Game>(
    spec: &Spec,
    net: &Net,
    games: &[&G],
    legal: &[&[u16]],
    cfg: &SearchCfg,
    rng: &mut SmallRng,
    sc: &mut Scratch,
) -> Vec<SearchResult> {
    let seeds: Vec<u64> = games.iter().map(|_| rng.gen()).collect();
    search_seeded(spec, net, games, legal, cfg, &seeds, sc)
}

/// `search_batch` with one random seed per root: what a search finds then
/// doesn't depend on which other roots share its batch.
pub fn search_seeded<G: Game>(
    spec: &Spec,
    net: &Net,
    games: &[&G],
    legal: &[&[u16]],
    cfg: &SearchCfg,
    seeds: &[u64],
    sc: &mut Scratch,
) -> Vec<SearchResult> {
    assert_eq!(seeds.len(), games.len());
    let mut rngs: Vec<SmallRng> = seeds
        .iter()
        .map(|&s| <SmallRng as rand::SeedableRng>::seed_from_u64(s ^ cfg.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)))
        .collect();
    let (mut logits, mut value) = (Vec::new(), Vec::new());
    net.evaluate(games, legal, sc, &mut logits, &mut value);
    let mut off = 0;
    let mut roots: Vec<Root> = games
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let l = legal[i].to_vec();
            let lg: Vec<f32> = logits[off..off + l.len()].to_vec();
            off += l.len();
            let gumbel: Vec<f32> = (0..l.len()).map(|_| -(-(rngs[i].gen::<f32>().max(1e-20)).ln()).ln()).collect();
            let mut order: Vec<usize> = (0..l.len()).collect();
            order.sort_by(|&x, &y| (gumbel[y] + lg[y]).partial_cmp(&(gumbel[x] + lg[x])).unwrap());
            order.truncate(cfg.k.min(l.len()));
            let p = g.mover().expect("search needs a game at a decision");
            let rv = value_margin(net, *g, &value[i * spec.max_players..(i + 1) * spec.max_players]);
            Root { p, qsum: vec![0.0; l.len()], visits: vec![0; l.len()], legal: l, logits: lg, gumbel, cands: order, root_value: rv, score_scale: spec.score_scale, phase: g.phase() }
        })
        .collect();

    // Sequential halving.
    let phases = (roots.iter().map(|r| r.cands.len()).max().unwrap_or(1) as f32).log2().ceil().max(1.0) as usize;
    for _phase in 0..phases {
        let mut sims: Vec<(usize, usize, G)> = Vec::new();
        for (ri, r) in roots.iter().enumerate() {
            if r.cands.len() <= 1 && r.visits.iter().any(|&v| v > 0) {
                continue;
            }
            let per = (cfg.sims / (phases * r.cands.len().max(1))).max(1);
            let rng = &mut rngs[ri];
            let mut imagine = || imagined(net, games[ri], r.p, rng);
            let worlds: Vec<G> = if cfg.same_worlds { (0..per).map(|_| imagine()).collect() } else { vec![] };
            for &c in &r.cands {
                for j in 0..per {
                    let mut w = if cfg.same_worlds { worlds[j].clone() } else { imagine() };
                    w.to_move();
                    w.apply(r.legal[c]);
                    sims.push((ri, c, w));
                }
            }
        }
        run_sims(spec, net, &mut sims, &mut roots, cfg, sc);
        // Keep the better half.
        for r in roots.iter_mut() {
            if r.cands.len() <= 1 {
                continue;
            }
            let qn = q_normaliser(r, cfg);
            let vm = v_mix(r);
            let mv = *r.visits.iter().max().unwrap();
            let score = |c: usize| -> f32 {
                let q = if r.visits[c] > 0 { (r.qsum[c] / r.visits[c] as f64) as f32 } else { vm };
                r.gumbel[c] + r.logits[c] + sigma(cfg, qn(q), mv)
            };
            let mut cs = r.cands.clone();
            cs.sort_by(|&x, &y| score(y).partial_cmp(&score(x)).unwrap());
            cs.truncate((cs.len() + 1) / 2);
            r.cands = cs;
        }
    }

    roots
        .into_iter()
        .map(|r| {
            let qn = q_normaliser(&r, cfg);
            let vm = v_mix(&r);
            let mv = *r.visits.iter().max().unwrap_or(&0);
            let choice = *r
                .cands
                .iter()
                .max_by(|&&x, &&y| {
                    let s = |c: usize| r.gumbel[c] + r.logits[c] + sigma(cfg, qn((r.qsum[c] / r.visits[c].max(1) as f64) as f32), mv);
                    s(x).partial_cmp(&s(y)).unwrap()
                })
                .unwrap();
            // Completed q: visited actions use their mean, others v_mix.
            let q: Vec<f32> = (0..r.legal.len())
                .map(|c| if r.visits[c] > 0 { (r.qsum[c] / r.visits[c] as f64) as f32 } else { f32::NAN })
                .collect();
            let z: Vec<f32> = (0..r.legal.len())
                .map(|c| r.logits[c] + sigma(cfg, qn(if q[c].is_nan() { vm } else { q[c] }), mv))
                .collect();
            let choice = match cfg.pick {
                0 => choice,
                pick => (0..z.len())
                    .filter(|&c| pick == 1 || r.visits[c] > 0)
                    .max_by(|&x, &y| z[x].partial_cmp(&z[y]).unwrap())
                    .unwrap_or(choice),
            };
            let mx = z.iter().cloned().fold(f32::MIN, f32::max);
            let e: Vec<f32> = z.iter().map(|v| (v - mx).exp()).collect();
            let s: f32 = e.iter().sum();
            SearchResult { choice, improved: e.iter().map(|v| v / s).collect(), q, visits: r.visits, root_value: r.root_value }
        })
        .collect()
}

/// The value that unvisited actions are completed with, and the zero point
/// of q: the paper's v_mix. It blends the root's own value estimate with the
/// prior-weighted mean q of the visited actions. Using the root value alone
/// would offset every visited action against every unvisited one whenever
/// the deeper leaf values run systematically higher or lower than the root's.
fn v_mix(r: &Root) -> f32 {
    let (mut pw, mut pq, mut n) = (0.0f64, 0.0f64, 0u64);
    let mx = r.logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let z: f64 = r.logits.iter().map(|&l| ((l - mx) as f64).exp()).sum();
    for c in 0..r.legal.len() {
        if r.visits[c] > 0 {
            let p = ((r.logits[c] - mx) as f64).exp() / z;
            pw += p;
            pq += p * r.qsum[c] / r.visits[c] as f64;
            n += r.visits[c] as u64;
        }
    }
    if n == 0 || pw <= 0.0 {
        return r.root_value;
    }
    ((r.root_value as f64 + n as f64 * pq / pw) / (1.0 + n as f64)) as f32
}

/// Map q (score units) into [0, 1] using the root's visited range (the
/// paper's min-max normalisation), including the root value.
fn q_normaliser(r: &Root, cfg: &SearchCfg) -> Box<dyn Fn(f32) -> f32> {
    if cfg.norm_scale >= 0.0 {
        let s = if cfg.norm_scale > 0.0 { cfg.norm_scale } else { r.score_scale };
        let base = v_mix(r);
        return Box::new(move |q: f32| (q - base) / s);
    }
    let mut lo = r.root_value;
    let mut hi = r.root_value;
    for c in 0..r.legal.len() {
        if r.visits[c] > 0 {
            let q = (r.qsum[c] / r.visits[c] as f64) as f32;
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    let span = (hi - lo).max(1e-6);
    Box::new(move |q: f32| ((q - lo) / span).clamp(0.0, 1.0))
}

/// Play every simulation to its leaf (batched), adding q to its root.
fn run_sims<G: Game>(
    spec: &Spec,
    net: &Net,
    sims: &mut Vec<(usize, usize, G)>,
    roots: &mut [Root],
    cfg: &SearchCfg,
    sc: &mut Scratch,
) {
    let mut depth = vec![0usize; sims.len()];
    let mut turns = vec![0u32; sims.len()];
    let mut live: Vec<usize> = (0..sims.len()).collect();
    let (mut logits, mut value) = (Vec::new(), Vec::new());
    let mut legals: Vec<Vec<u16>> = Vec::new();
    while !live.is_empty() {
        // Advance each live sim to a decision; finish those at a leaf.
        let mut need: Vec<(usize, bool)> = Vec::new(); // (sim, is_leaf)
        for &i in &live {
            let (ri, c, g) = &mut sims[i];
            let p = roots[*ri].p;
            match g.to_move() {
                None => {
                    let m = exact_margin(&g.scores(), p as usize);
                    roots[*ri].qsum[*c] += m as f64;
                    roots[*ri].visits[*c] += 1;
                }
                Some(m) => {
                    // Count each of p's turn-level decisions once (to_move is
                    // re-entered only after an action, so each visit is new).
                    if m == p && g.decision_kind() == 0 {
                        turns[i] += 1;
                    }
                    let there = match cfg.ahead {
                        0 => !cfg.to_end && turns[i] >= cfg.turns.max(1),
                        n => m == p && g.phase() >= roots[*ri].phase + n,
                    };
                    let leaf = there || depth[i] >= cfg.max_depth;
                    need.push((i, leaf));
                }
            }
        }
        if need.is_empty() {
            break;
        }
        legals.resize_with(need.len(), Vec::new);
        for (r, &(i, _)) in need.iter().enumerate() {
            legals[r].clear();
            sims[i].2.legal(&mut legals[r]);
        }
        {
            let gs: Vec<&G> = need.iter().map(|&(i, _)| &sims[i].2).collect();
            let ls: Vec<&[u16]> = legals[..need.len()].iter().map(|l| l.as_slice()).collect();
            net.evaluate(&gs, &ls, sc, &mut logits, &mut value);
        }
        let mut next = Vec::new();
        let mut off = 0;
        for (r, &(i, leaf)) in need.iter().enumerate() {
            let lg = &logits[off..off + legals[r].len()];
            off += legals[r].len();
            let (ri, c, g) = &mut sims[i];
            if leaf {
                let p = roots[*ri].p;
                let mover = g.mover().expect("a leaf is a decision");
                let row = &value[r * spec.max_players..(r + 1) * spec.max_players];
                // The leaf is p's own decision unless the depth cap hit.
                let m = if mover == p { value_margin(net, &*g, row) } else { -value_margin(net, &*g, row) / ((g.n_players() - 1).max(1) as f32) };
                roots[*ri].qsum[*c] += m as f64;
                roots[*ri].visits[*c] += 1;
            } else {
                let mut best = 0;
                for j in 1..lg.len() {
                    if lg[j] > lg[best] {
                        best = j;
                    }
                }
                g.apply(legals[r][best]);
                depth[i] += 1;
                next.push(i);
            }
        }
        live = next;
    }
    sims.clear();
}
