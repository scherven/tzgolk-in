//! What a net "thinks" at a decision, for the page:
//! - its policy (prior) over every legal action;
//! - its predicted final score for every seat;
//! - its predicted final scores right after each of the top candidates,
//!   averaged over worlds re-dealt from the mover's view (it never sees
//!   cards it couldn't);
//! - for a search agent, the search's visits, mean q and improved policy.

use crate::BrassGame;
use rand::rngs::SmallRng;
use selfplay::nn::{softmax, Net, Scratch};
use selfplay::search::{search_batch, SearchCfg};
use selfplay::Game;
use serde_json::{json, Value};

/// Candidates whose aftermath is evaluated, and worlds per candidate.
const TOP: usize = 12;
const WORLDS: usize = 6;

#[derive(Clone, Debug)]
pub struct SearchInfo {
    /// Index into `legal` of the search's pick (its Gumbel sample included).
    pub choice: usize,
    pub visits: Vec<u32>,
    pub q: Vec<f32>,
    pub improved: Vec<f32>,
    pub root: f32,
}

#[derive(Clone, Debug)]
pub struct Think {
    pub advisor: String,
    pub mover: u8,
    pub legal: Vec<u16>,
    pub prior: Vec<f32>,
    /// Predicted final score per seat (absolute seats).
    pub value: Vec<f32>,
    /// Per legal action: predicted final scores after it (None = not evaluated).
    pub after: Vec<Option<Vec<f32>>>,
    /// Per legal action: spread (sd) of the mover's predicted margin across
    /// the re-dealt worlds; how much the hidden cards matter to the guess.
    pub spread: Vec<Option<f32>>,
    pub search: Option<SearchInfo>,
}

/// Predicted final scores by absolute seat, from one value row (relative to
/// the mover of `g`; residual nets predict on top of "if the era ended now").
pub fn abs_scores(net: &Net, g: &BrassGame, row: &[f32]) -> Vec<f32> {
    let n = g.n_players() as usize;
    let p = g.clone().to_move().unwrap_or(0) as usize;
    let mut base = vec![0.0f32; n];
    if net.residual {
        g.baseline(&mut base);
    }
    let mut out = vec![0.0f32; n];
    for r in 0..n {
        let seat = (p + r) % n;
        out[seat] = row[r] + base[seat];
    }
    out
}

/// One batch: predicted final scores for each game (exact when it is over).
pub fn values(net: &Net, games: &[BrassGame], sc: &mut Scratch) -> Vec<Vec<f32>> {
    let mp = BrassGame::spec().max_players;
    let live: Vec<usize> = (0..games.len()).filter(|&i| !games[i].s.over).collect();
    let mut out: Vec<Vec<f32>> = games.iter().map(|g| g.scores()).collect();
    if live.is_empty() {
        return out;
    }
    let refs: Vec<&BrassGame> = live.iter().map(|&i| &games[i]).collect();
    let legals: Vec<Vec<u16>> = refs
        .iter()
        .map(|g| {
            let mut l = Vec::new();
            g.legal(&mut l);
            l
        })
        .collect();
    let lrefs: Vec<&[u16]> = legals.iter().map(|l| l.as_slice()).collect();
    let (mut lg, mut v) = (Vec::new(), Vec::new());
    net.evaluate(&refs, &lrefs, sc, &mut lg, &mut v);
    for (k, &i) in live.iter().enumerate() {
        out[i] = abs_scores(net, &games[i], &v[k * mp..(k + 1) * mp]);
    }
    out
}

/// Analyse the decision at `g` (settled, at a decision) with `net`, and with
/// `search` if given.
pub fn analyse(advisor: &str, net: &Net, g: &BrassGame, search: Option<&SearchCfg>, rng: &mut SmallRng, sc: &mut Scratch) -> Think {
    let mut gm = *g;
    let p = gm.to_move().expect("analyse needs a decision");
    let mut legal = Vec::new();
    gm.legal(&mut legal);
    let (mut lg, mut v, mut prior) = (Vec::new(), Vec::new(), Vec::new());
    net.evaluate(&[&gm], &[legal.as_slice()], sc, &mut lg, &mut v);
    softmax(&lg, 1.0, &mut prior);
    let value = abs_scores(net, &gm, &v);

    // Aftermath of the top candidates, in worlds re-dealt from p's view.
    let mut order: Vec<usize> = (0..legal.len()).collect();
    order.sort_by(|&a, &b| prior[b].partial_cmp(&prior[a]).unwrap());
    order.truncate(TOP);
    let mut worlds = Vec::new();
    let mut owner = Vec::new();
    for &c in &order {
        for _ in 0..WORLDS {
            let mut w = gm.determinize(p, rng);
            w.to_move();
            w.apply(legal[c]);
            w.to_move();
            worlds.push(w);
            owner.push(c);
        }
    }
    let vals = values(net, &worlds, sc);
    let n = gm.n_players() as usize;
    let mut after: Vec<Option<Vec<f32>>> = vec![None; legal.len()];
    let mut ms: Vec<Vec<f32>> = vec![Vec::new(); legal.len()];
    for (k, &c) in owner.iter().enumerate() {
        let acc = after[c].get_or_insert_with(|| vec![0.0; n]);
        for s in 0..n {
            acc[s] += vals[k][s] / WORLDS as f32;
        }
        ms[c].push(super::check::margin(&vals[k], p as usize));
    }
    let spread: Vec<Option<f32>> = ms
        .iter()
        .map(|m| {
            (m.len() > 1).then(|| {
                let mu = m.iter().sum::<f32>() / m.len() as f32;
                (m.iter().map(|x| (x - mu).powi(2)).sum::<f32>() / (m.len() - 1) as f32).sqrt()
            })
        })
        .collect();

    let search = search.map(|cfg| {
        let r = search_batch(&BrassGame::spec(), net, &[&gm], &[legal.as_slice()], cfg, rng, sc).remove(0);
        SearchInfo { choice: r.choice, visits: r.visits, q: r.q, improved: r.improved, root: r.root_value }
    });
    Think { advisor: advisor.to_string(), mover: p, legal, prior, value, after, spread, search }
}

fn nan_null(x: f32) -> Value {
    if x.is_finite() {
        json!((x * 100.0).round() / 100.0)
    } else {
        Value::Null
    }
}

impl Think {
    /// Index into `legal` of the action the net itself would pick.
    pub fn net_choice(&self) -> usize {
        if let Some(s) = &self.search {
            return s.choice;
        }
        (0..self.prior.len()).max_by(|&a, &b| self.prior[a].partial_cmp(&self.prior[b]).unwrap()).unwrap_or(0)
    }

    pub fn to_json(&self) -> Value {
        let r = |v: &Vec<f32>| v.iter().map(|&x| nan_null(x)).collect::<Vec<_>>();
        json!({
            "advisor": self.advisor, "mover": self.mover, "legal": self.legal,
            "prior": r(&self.prior), "value": r(&self.value),
            "after": self.after.iter().map(|a| a.as_ref().map(r)).collect::<Vec<_>>(),
            "spread": self.spread.iter().map(|s| s.map(nan_null)).collect::<Vec<_>>(),
            "search": self.search.as_ref().map(|s| json!({"visits": s.visits, "q": r(&s.q), "improved": r(&s.improved), "root": nan_null(s.root)})),
            "net_choice": self.net_choice(),
        })
    }
}
