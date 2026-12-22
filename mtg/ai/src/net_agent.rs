//! `net:...`: a room agent driven by trained nets (selfplay safetensors).
//!
//!   net:pick=PATH,build=PATH,play=PATH[,temp=T][,combat=MODE][,timing][,noeffect]
//!
//! On a command line (`room run --agents`, which splits seats on commas)
//! separate the parts with `+` instead: `net:pick=A+play=B*1,heuristic*7`.
//!
//! Any phase without a net falls back to the heuristic agent. `temp` 0
//! (default) plays the argmax; above 0 it samples at that temperature. Every
//! decision reports the net's probabilities as its weights (the viewer's bars).
//!
//! `combat` overrides how the play net declares attacks and blocks (0 from
//! phase's list, 1 one creature at a time, 2 as phase's AI would; default: as
//! it was trained; see `combat`). It has to follow `play`.
//!
//! `timing` / `noeffect` put the room's timing rules (`mtg_room::timing`)
//! over the play net: a forced cast is played, and a struck candidate is
//! never chosen (the net's best remaining candidate is).
//!
//! Inputs are built by the same encoders as the selfplay layers, from the
//! observation structs only, so a net here sees what it saw in training.

use std::sync::Arc;

use engine::types::actions::GameAction;
use mtg_room::agent::{Agent, Built, Decided};
use mtg_room::cards::CardPool;
use mtg_room::heuristic::HeuristicAgent;
use mtg_room::obs::{BuildObs, PickObs, PlayObs};
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use selfplay::nn::{softmax, Net, Scratch};

use crate::build::BuildView;
use crate::combat::{self, Declaration};
use crate::draft::PickView;
use crate::encoder::{Detached, Encoder};
use crate::play::PlayDecision;

pub struct NetAgent {
    spec: String,
    pick: Option<Net>,
    build: Option<Net>,
    play: Option<Net>,
    temp: f32,
    fallback: HeuristicAgent,
    sc: Scratch,
    timing: Option<mtg_room::timing::Timing>,
    /// `floor`: the rules floor plays forced moves and strikes moves first (mtg_ai::floor).
    floor: bool,
}

/// Registered with the room (`register_agent_factory`) by the `mtg` binary.
pub fn factory(spec: &str, cards: &Arc<CardPool>, _seed: u64) -> Option<Result<Box<dyn Agent>, String>> {
    if let Some(made) = crate::floor::factory(spec, cards, _seed) {
        return Some(made);
    }
    let rest = spec.strip_prefix("net:")?;
    Some(NetAgent::parse(spec, rest, cards).map(|a| Box::new(a) as Box<dyn Agent>))
}

impl NetAgent {
    fn parse(spec: &str, rest: &str, cards: &Arc<CardPool>) -> Result<NetAgent, String> {
        let mut agent = NetAgent {
            spec: spec.to_string(),
            pick: None,
            build: None,
            play: None,
            temp: 0.0,
            fallback: HeuristicAgent::new(Arc::clone(cards)),
            sc: Scratch::default(),
            timing: None,
            floor: false,
        };
        for part in rest.split([',', '+']).filter(|p| !p.is_empty()) {
            if part == "floor" {
                agent.floor = true;
                continue;
            }
            if part == "timing" || part == "noeffect" {
                let t = agent.timing.get_or_insert_with(|| {
                    let mut t = mtg_room::timing::Timing::new(Arc::clone(cards));
                    t.text_rules = false;
                    t
                });
                if part == "timing" { t.text_rules = true } else { t.no_effect = true }
                continue;
            }
            let (k, v) = part.split_once('=').ok_or(format!("net agent: bad part '{part}' (want key=value)"))?;
            let err = |e: std::io::Error| format!("net agent {k}: {e}");
            match k {
                "pick" => agent.pick = Some(Net::load_for::<Detached<PickView>>(v, &PickView::spec()).map_err(err)?),
                "build" => agent.build = Some(Net::load_for::<Detached<BuildView>>(v, &BuildView::spec()).map_err(err)?),
                "play" => agent.play = Some(Net::load_for::<Detached<PlayDecision>>(v, &PlayDecision::spec()).map_err(err)?),
                "combat" => match &mut agent.play {
                    Some(n) => n.mode = v.parse().map_err(|_| format!("net agent: bad combat mode '{v}'"))?,
                    None => return Err("net agent: combat=MODE goes after play=PATH".into()),
                },
                "temp" => agent.temp = v.parse().map_err(|_| format!("net agent: bad temp '{v}'"))?,
                _ => return Err(format!("net agent: unknown key '{k}' (pick, build, play, temp, combat, timing, noeffect)")),
            }
        }
        // A net trained on the floor always plays on it.
        agent.floor |= agent.play.as_ref().is_some_and(|n| n.mode == combat::FLOOR);
        Ok(agent)
    }
}

/// What the floor's advice takes off each action id's log-odds; nothing for a
/// net trained on the floor, which has the advice as an input.
fn leans(d: &PlayDecision) -> impl Fn(u16) -> f32 {
    let (ids, advice) = (d.ids.clone(), if d.mode == combat::FLOOR { Vec::new() } else { d.advice.clone() });
    move |id| ids.iter().position(|x| *x == id).and_then(|i| advice.get(i).copied().flatten()).map_or(0.0, |why| why.lean())
}

/// Evaluate one decision: (legal ids, probabilities, chosen position).
fn choose<E: Encoder>(net: &Net, sc: &mut Scratch, e: E, temp: f32, rng: &mut ChaCha8Rng) -> (Vec<u16>, Vec<f32>, usize) {
    choose_leaning(net, sc, e, |_| 0.0, temp, rng)
}

/// [`choose`] with `lean(id)` taken off each option's log-odds first.
fn choose_leaning<E: Encoder>(net: &Net, sc: &mut Scratch, e: E, lean: impl Fn(u16) -> f32, temp: f32, rng: &mut ChaCha8Rng) -> (Vec<u16>, Vec<f32>, usize) {
    let g = Detached(e);
    let mut legal = Vec::new();
    g.0.legal(&mut legal);
    let (mut logits, mut value, mut probs) = (Vec::new(), Vec::new(), Vec::new());
    net.evaluate(&[&g], &[&legal], sc, &mut logits, &mut value);
    logits.iter_mut().zip(&legal).for_each(|(x, id)| *x -= lean(*id));
    softmax(&logits, temp.max(1e-3), &mut probs);
    let pick = if temp <= 0.0 {
        (0..probs.len()).max_by(|&a, &b| probs[a].total_cmp(&probs[b]).then(b.cmp(&a))).unwrap_or(0)
    } else {
        let mut x: f32 = rng.random();
        let mut i = 0;
        while i + 1 < probs.len() && x >= probs[i] {
            x -= probs[i];
            i += 1;
        }
        i
    };
    // Report probabilities at temperature 1 (the net's own distribution).
    softmax(&logits, 1.0, &mut probs);
    (legal, probs, pick)
}

impl Agent for NetAgent {
    fn label(&self) -> String {
        self.spec.clone()
    }

    fn pick(&mut self, obs: &PickObs, rng: &mut ChaCha8Rng) -> Decided {
        let Some(net) = &self.pick else { return self.fallback.pick(obs, rng) };
        let view = PickView::from_obs(obs);
        let (ids, index_of) = (view.ids.clone(), view.index_of.clone());
        let (legal, probs, k) = choose(net, &mut self.sc, view, self.temp, rng);
        let vocab = &crate::ctx::ctx().vocab;
        let weights = obs
            .pack
            .iter()
            .map(|c| legal.iter().position(|&id| id == vocab.id(&c.name) as u16).map_or(0.0, |j| probs[j]))
            .collect();
        let j = ids.iter().position(|&id| id == legal[k]).unwrap_or(0);
        Decided::weighted(index_of[j], weights)
    }

    fn build(&mut self, obs: &BuildObs, rng: &mut ChaCha8Rng) -> Built {
        let Some(net) = &self.build else { return self.fallback.build(obs, rng) };
        let pool: Vec<String> = obs.pool.iter().map(|c| c.name.clone()).collect();
        let mut view = BuildView::new(pool.clone(), obs.min_deck_size);
        let vocab = &crate::ctx::ctx().vocab;
        let mut first: Option<(Vec<u16>, Vec<f32>)> = None;
        loop {
            view.skip_forced();
            if view.done() {
                break;
            }
            let (legal, probs, k) = choose(net, &mut self.sc, view.clone(), self.temp, rng);
            if first.is_none() {
                first = Some((legal.clone(), probs.clone()));
            }
            view.apply(legal[k]);
        }
        let pool_weights = match &first {
            Some((legal, probs)) => pool
                .iter()
                .map(|c| legal.iter().position(|&id| id == vocab.id(c) as u16).map_or(0.0, |j| probs[j]))
                .collect(),
            None => Vec::new(),
        };
        Built {
            deck: view.deck,
            pool_weights,
            note: Some("build net: one card at a time, then basics; weights are its first-step probabilities".into()),
        }
    }

    fn act(&mut self, obs: &PlayObs, rng: &mut ChaCha8Rng) -> Decided {
        let Some(net) = &self.play else { return self.fallback.act(obs, rng) };
        // As in `PlayGame`: a net trained in steps gets every legal
        // declaration and damage split, the others phase's list.
        let listed = obs.candidates.len();
        let mut candidates = obs.candidates.to_vec();
        if combat::in_steps(net.mode) {
            candidates.extend(combat::more_splits(obs.view()));
        }
        let mut decision = PlayDecision::new(
            obs.view().clone(),
            obs.seat,
            candidates,
            Arc::new(obs.deck.to_vec()),
            obs.match_memory.opponent_cards_seen.clone(),
            Vec::new(),
        );
        decision.mode = net.mode;
        if self.floor {
            decision.world = Some(obs.world());
        }
        let on_list = |a: &GameAction| obs.candidates.iter().position(|c| c.action == *a).unwrap_or(0);
        let declared = match net.mode {
            m if combat::in_steps(m) => Declaration::start(obs.view(), obs.seat).map(|mut d| loop {
                decision.step_to(d.clone());
                if self.floor {
                    crate::floor::apply(&mut decision);
                }
                let (legal, _, k) = choose_leaning(net, &mut self.sc, decision.clone(), leans(&decision), self.temp, rng);
                if !d.choose(decision.index_of(legal[k]).unwrap_or(0)) {
                    break d.finish(obs.view());
                }
            }),
            combat::PLANNED => combat::planned(obs.view(), obs.seat),
            _ => None,
        };
        if let Some(action) = declared.filter(|_| listed > 1) {
            return Decided { index: on_list(&action), weights: Vec::new(), free: Some(action) };
        }
        if self.floor {
            crate::floor::apply(&mut decision);
        }
        let ids = decision.ids.clone();
        if ids.iter().filter(|&&x| x != u16::MAX).count() <= 1 {
            return Decided::bare(ids.iter().position(|&x| x != u16::MAX).unwrap_or(0));
        }
        let verdict = self.timing.as_mut().map(|t| t.judge(obs.view(), obs.seat, obs.candidates));
        let all = decision.candidates.clone();
        let lean = leans(&decision);
        let (legal, probs, k) = choose_leaning(net, &mut self.sc, decision, lean, self.temp, rng);
        let weights: Vec<f32> = ids.iter().map(|id| legal.iter().position(|l| l == id).map_or(0.0, |j| probs[j])).collect();
        let mut index = ids.iter().position(|&id| id == legal[k]).unwrap_or(0);
        if let Some(v) = verdict {
            if let Some(i) = v.forced {
                return Decided::weighted(i, weights);
            }
            if v.struck.contains(&index) {
                if let Some(i) = (0..ids.len())
                    .filter(|i| ids[*i] != u16::MAX && !v.struck.contains(i))
                    .max_by(|&a, &b| weights[a].total_cmp(&weights[b]))
                {
                    index = i;
                }
            }
        }
        // A damage split of our own: phase's stands in if the engine refuses it.
        let free = (index >= listed).then(|| all[index].action.clone());
        Decided { index: if free.is_some() { 0 } else { index }, weights, free }
    }
}
