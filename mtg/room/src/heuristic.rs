//! `heuristic`: our own baseline drafter, builder and player.
//!
//! Rules of thumb only, no search. Fair: picks see `PickObs`, builds see
//! `BuildObs`, play sees the seat's filtered view (`PlayObs::view`). It is the
//! evaluation anchor learned agents are measured against, and every weight it
//! reports is the score it ranked by (shown in the viewer).
//!
//! Card value comes from rules text only (`vocab::card_features`) plus rarity,
//! which is printed on the card, so it works for any set or cube.

use std::collections::HashMap;
use std::sync::Arc;

use draft_core::types::DraftCardInstance;
use engine::game::game_object::GameObject;
use engine::game::object_reads::Reader;
use engine::types::ability::TargetRef;
use engine::types::actions::{GameAction, MulliganChoice};
use engine::types::card_type::CoreType;
use engine::types::game_state::GameState;
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use rand_chacha::ChaCha8Rng;

use crate::agent::{Agent, Built, Decided};
use crate::cards::CardPool;
use crate::obs::{BuildObs, PickObs, PlayObs};
use crate::vocab::{card_features, CARD_F};

const COLOURS: [(&str, &str); 5] = [("W", "Plains"), ("U", "Island"), ("B", "Swamp"), ("R", "Mountain"), ("G", "Forest")];

pub struct HeuristicAgent {
    cards: Arc<CardPool>,
    features: HashMap<String, [u8; CARD_F]>,
    spec: String,
    /// `values=PATH`: card values from a file ({name: value}) replace
    /// `card_value` (heuristic lab: text evaluators drafting and building).
    values: Option<Arc<HashMap<String, f32>>>,
    /// Build quotas: at least this many creatures / 2-mana creatures.
    min_creatures: usize,
    min_twos: usize,
    /// `lands=curve`: 16 lands when the spells' mean mana value is at most
    /// 2.8, else 17.
    curve_lands: bool,
    /// `timing`: hold flash creatures, skip do-nothing casts (`timing.rs`).
    timing: Option<crate::timing::Timing>,
}

impl HeuristicAgent {
    pub fn new(cards: Arc<CardPool>) -> Self {
        Self { cards, features: HashMap::new(), spec: "heuristic".into(), values: None, min_creatures: 0, min_twos: 0, curve_lands: false, timing: None }
    }

    /// `heuristic[:values=PATH][:creatures=N][:twos=N][:lands=curve][:timing][:noeffect]`.
    pub fn from_spec(spec: &str, cards: Arc<CardPool>) -> Result<Self, String> {
        let mut a = Self::new(cards);
        a.spec = spec.to_string();
        for part in spec.split(':').skip(1).filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            let n = || v.parse::<usize>().map_err(|_| format!("heuristic: bad {k}={v}"));
            match k {
                "values" => {
                    let text = std::fs::read_to_string(v).map_err(|e| format!("heuristic values {v}: {e}"))?;
                    let m: HashMap<String, f32> = serde_json::from_str(&text).map_err(|e| format!("heuristic values {v}: {e}"))?;
                    a.values = Some(Arc::new(m));
                }
                "creatures" => a.min_creatures = n()?,
                "twos" => a.min_twos = n()?,
                "lands" if v == "curve" => a.curve_lands = true,
                "timing" | "noeffect" => {
                    let t = a.timing.get_or_insert_with(|| {
                        let mut t = crate::timing::Timing::new(Arc::clone(&a.cards));
                        t.text_rules = false;
                        t
                    });
                    if k == "timing" { t.text_rules = true } else { t.no_effect = true }
                }
                _ => return Err(format!("heuristic: unknown part '{part}' (values=PATH, creatures=N, twos=N, lands=curve, timing, noeffect)")),
            }
        }
        Ok(a)
    }

    fn feat(&mut self, name: &str) -> [u8; CARD_F] {
        if let Some(f) = self.features.get(name) {
            return *f;
        }
        let db = &self.cards.db;
        let f = db
            .get_face_by_name(name)
            .or_else(|| name.split(" // ").next().and_then(|front| db.get_face_by_name(front)))
            .map_or([0; CARD_F], card_features);
        self.features.insert(name.to_string(), f);
        f
    }

    /// Stand-alone card value: body for creatures, a flat value for spells,
    /// plus rarity (rarer cards are stronger on average in limited).
    fn quality(&mut self, card: &DraftCardInstance) -> f32 {
        // A values file never prices non-creature lands: a high land value
        // made the deck builder play 19 lands (heuristic lab, 2026-12-19).
        let f = self.feat(&card.name);
        if f[13] > 0 && f[10] == 0 {
            return card_value(&f, &card.rarity);
        }
        if let Some(v) = self.values.as_ref().and_then(|m| m.get(&card.name).or_else(|| card.name.split(" // ").next().and_then(|f| m.get(f)))) {
            return *v;
        }
        card_value(&self.feat(&card.name), &card.rarity)
    }

    fn is_creature_card(&mut self, name: &str) -> bool {
        self.feat(name)[10] > 0
    }

    fn mana_value(&mut self, name: &str) -> u8 {
        self.feat(name)[0]
    }

    /// Enforce the build quotas on the chosen spells, swapping in the best
    /// unused on-colour cards for the weakest chosen ones.
    fn apply_quotas(&mut self, spells: &mut Vec<(f32, DraftCardInstance)>, spare: &mut Vec<(f32, DraftCardInstance)>) {
        spare.sort_by(|x, y| y.0.total_cmp(&x.0));
        for _ in 0..30 {
            let creatures = spells.iter().filter(|(_, c)| self.is_creature_card(&c.name)).count();
            let twos = spells.iter().filter(|(_, c)| self.is_creature_card(&c.name) && self.mana_value(&c.name) == 2).count();
            let (want, out_ok): (Box<dyn Fn(&mut Self, &DraftCardInstance) -> bool>, Box<dyn Fn(&mut Self, &DraftCardInstance) -> bool>) =
                if creatures < self.min_creatures {
                    (Box::new(|a, c| a.is_creature_card(&c.name)), Box::new(|a, c| !a.is_creature_card(&c.name)))
                } else if twos < self.min_twos {
                    let min_c = self.min_creatures;
                    (Box::new(|a, c| a.is_creature_card(&c.name) && a.mana_value(&c.name) == 2),
                     Box::new(move |a, c| a.mana_value(&c.name) != 2 && (creatures > min_c || !a.is_creature_card(&c.name))))
                } else {
                    return;
                };
            let Some(i) = (0..spare.len()).find(|&i| want(self, &spare[i].1)) else { return };
            let Some(j) = (0..spells.len()).filter(|&j| out_ok(self, &spells[j].1)).min_by(|&x, &y| spells[x].0.total_cmp(&spells[y].0)) else { return };
            let incoming = spare.remove(i);
            let outgoing = std::mem::replace(&mut spells[j], incoming);
            spare.push(outgoing);
            spare.sort_by(|x, y| y.0.total_cmp(&x.0));
        }
    }
}

pub fn card_value(f: &[u8; CARD_F], rarity: &str) -> f32 {
    let mv = f32::from(f[0]);
    let keywords = f[22..36].iter().filter(|&&b| b > 0).count() as f32;
    let abilities = f32::from(f[36] + f[37] + f[38]);
    let mut v = if f[13] > 0 && f[10] == 0 {
        0.4 // non-creature land: only fixing lands are drafted, and we can't tell which
    } else if f[14] > 0 {
        2.5
    } else if f[10] > 0 {
        let (p, t) = (f32::from(f[18].saturating_sub(1)), f32::from(f[19].saturating_sub(1)));
        1.2 * (p + t) / (mv + 1.0) + 0.3 * keywords + 0.25 * abilities.min(3.0)
    } else if f[12] > 0 || f[15] > 0 {
        1.3 + 0.2 * abilities.min(3.0)
    } else {
        0.9 + 0.2 * abilities.min(3.0)
    };
    if mv >= 7.0 {
        v *= 0.7;
    }
    v + match rarity.to_ascii_lowercase().as_str() {
        "mythic" => 0.8,
        "rare" => 0.6,
        "uncommon" => 0.2,
        _ => 0.0,
    }
}

/// Colour weights of a set of cards (sum of quality per colour letter).
fn colour_weights(cards: &[(f32, &DraftCardInstance)]) -> [f32; 5] {
    let mut w = [0.0f32; 5];
    for (q, card) in cards {
        for c in &card.colors {
            if let Some(i) = COLOURS.iter().position(|(l, _)| l == c) {
                w[i] += q.max(0.0);
            }
        }
    }
    w
}

fn top_two(w: &[f32; 5]) -> [usize; 2] {
    let mut order: Vec<usize> = (0..5).collect();
    order.sort_by(|&a, &b| w[b].total_cmp(&w[a]));
    [order[0], order[1]]
}

fn on_colour(card: &DraftCardInstance, pair: [usize; 2]) -> bool {
    card.colors.iter().all(|c| pair.iter().any(|&i| COLOURS[i].0 == c))
}

impl Agent for HeuristicAgent {
    fn label(&self) -> String {
        self.spec.clone()
    }

    fn pick(&mut self, obs: &PickObs, _rng: &mut ChaCha8Rng) -> Decided {
        let pool: Vec<(f32, &DraftCardInstance)> = obs.pool.iter().map(|c| (self.quality(c), c)).collect();
        // Committed after five picks: off-colour cards lose value, more so later.
        let pair = (pool.len() >= 5).then(|| top_two(&colour_weights(&pool)));
        let penalty = if obs.pack_number == 0 { 0.6 } else { 0.35 };
        let weights: Vec<f32> = obs
            .pack
            .iter()
            .map(|card| {
                let q = self.quality(card);
                match pair {
                    Some(p) if !on_colour(card, p) => q * penalty,
                    _ => q,
                }
            })
            .collect();
        Decided::weighted(argmax(&weights), weights)
    }

    fn build(&mut self, obs: &BuildObs, _rng: &mut ChaCha8Rng) -> Built {
        let scored: Vec<(f32, &DraftCardInstance)> = obs.pool.iter().map(|c| (self.quality(c), c)).collect();
        let spells_wanted = obs.min_deck_size.saturating_sub(17).max(1);
        // The colour pair whose best on-colour spells add up highest.
        let mut best = ([0usize, 1], f32::MIN);
        for a in 0..5 {
            for b in a + 1..5 {
                let mut q: Vec<f32> = scored
                    .iter()
                    .filter(|(_, c)| !is_basic(&c.name) && on_colour(c, [a, b]))
                    .map(|(q, _)| *q)
                    .collect();
                q.sort_by(|x, y| y.total_cmp(x));
                let total: f32 = q.iter().take(spells_wanted).sum();
                if total > best.1 {
                    best = ([a, b], total);
                }
            }
        }
        let pair = best.0;
        let mut spells: Vec<(f32, &DraftCardInstance)> = scored
            .iter()
            .filter(|(_, c)| !is_basic(&c.name) && on_colour(c, pair))
            .cloned()
            .collect();
        spells.sort_by(|x, y| y.0.total_cmp(&x.0));
        let mut spare: Vec<(f32, DraftCardInstance)> = spells.iter().skip(spells_wanted).map(|(q, c)| (*q, (*c).clone())).collect();
        spells.truncate(spells_wanted);
        let mut chosen: Vec<(f32, DraftCardInstance)> = spells.iter().map(|(q, c)| (*q, (*c).clone())).collect();
        if self.curve_lands && !spare.is_empty() {
            let mean = chosen.iter().map(|(_, c)| f32::from(self.mana_value(&c.name))).sum::<f32>() / chosen.len().max(1) as f32;
            if mean <= 2.8 {
                chosen.push(spare.remove(0));
            }
        }
        if self.min_creatures > 0 || self.min_twos > 0 {
            self.apply_quotas(&mut chosen, &mut spare);
        }
        let spells: Vec<(f32, &DraftCardInstance)> = chosen.iter().map(|(q, c)| (*q, c)).collect();
        let mut deck: Vec<String> = spells.iter().map(|(_, c)| c.name.clone()).collect();
        // Basics split by the colour weight of the chosen spells.
        let w = colour_weights(&spells);
        let (wa, wb) = (w[pair[0]].max(0.01), w[pair[1]].max(0.01));
        let lands = obs.min_deck_size.saturating_sub(deck.len());
        let first = ((lands as f32) * wa / (wa + wb)).round() as usize;
        deck.extend(std::iter::repeat_n(COLOURS[pair[0]].1.to_string(), first));
        deck.extend(std::iter::repeat_n(COLOURS[pair[1]].1.to_string(), lands - first));
        Built {
            deck,
            pool_weights: scored.iter().map(|(q, _)| *q).collect(),
            note: Some(format!(
                "{}: colour pair {}{} (best sum of its top {} cards), top on-colour cards by card value, basics split by colour weight",
                self.spec, COLOURS[pair[0]].0, COLOURS[pair[1]].0, spells_wanted
            )),
        }
    }

    fn act(&mut self, obs: &PlayObs, _rng: &mut ChaCha8Rng) -> Decided {
        let view = obs.view();
        let me = obs.seat;
        let board = Board::new(view, me);
        let mut weights: Vec<f32> = obs.candidates.iter().map(|c| board.score(&c.action)).collect();
        if let Some(t) = self.timing.as_mut() {
            let v = t.judge(view, me, obs.candidates);
            if let Some(i) = v.forced {
                return Decided::weighted(i, weights);
            }
            for i in v.struck {
                weights[i] = -1.0e6;
            }
        }
        Decided::weighted(argmax(&weights), weights)
    }
}

/// The heuristic's score for each candidate at a decision, from the seat's
/// filtered view. Also an input feature for learned play nets.
pub fn score_actions(view: &GameState, me: PlayerId, candidates: &[engine::ai_support::CandidateAction]) -> Vec<f32> {
    let board = Board::new(view, me);
    candidates.iter().map(|c| board.score(&c.action)).collect()
}

/// The heuristic's pick weights for a pack, standalone (for bots in the
/// selfplay draft layer).
pub fn pick_weights(cards: &Arc<CardPool>, obs: &PickObs) -> Vec<f32> {
    let mut agent = HeuristicAgent::new(Arc::clone(cards));
    let mut rng = <ChaCha8Rng as rand::SeedableRng>::seed_from_u64(0);
    agent.pick(obs, &mut rng).weights
}

fn is_basic(name: &str) -> bool {
    COLOURS.iter().any(|(_, b)| *b == name)
}

/// Highest score; ties go to the lowest index (phase's stable candidate order).
fn argmax(scores: &[f32]) -> usize {
    let mut best = 0;
    for (i, s) in scores.iter().enumerate() {
        if *s > scores[best] {
            best = i;
        }
    }
    best
}

/// What the heuristic reads off the seat's view.
struct Board<'a> {
    view: &'a GameState,
    me: PlayerId,
    my_life: i32,
    opp_life: i32,
    /// Opponent's untapped creatures: (power, toughness).
    opp_blockers: Vec<(i32, i32)>,
    /// Total power the opponent attacks with (for blocks).
    incoming: i32,
}

impl<'a> Board<'a> {
    fn new(view: &'a GameState, me: PlayerId) -> Self {
        let life = |p: PlayerId| view.players.iter().find(|pl| pl.id == p).map_or(20, |pl| pl.life);
        let opp = PlayerId(1 - me.0.min(1));
        let mut opp_blockers = Vec::new();
        for o in view.objects.values() {
            if o.zone == Zone::Battlefield && o.controller != me && is_creature(o) && !o.tapped {
                opp_blockers.push((o.power(Reader::Outside).unwrap_or(0), o.toughness(Reader::Outside).unwrap_or(0)));
            }
        }
        let incoming = view
            .objects
            .values()
            .filter(|o| o.zone == Zone::Battlefield && o.controller != me && is_creature(o) && o.tapped)
            .map(|o| o.power(Reader::Outside).unwrap_or(0).max(0))
            .sum();
        Self { view, me, my_life: life(me), opp_life: life(opp), opp_blockers, incoming }
    }

    fn obj(&self, id: ObjectId) -> Option<&GameObject> {
        self.view.objects.get(&id)
    }

    fn score(&self, action: &GameAction) -> f32 {
        match action {
            GameAction::PassPriority => 0.0,
            GameAction::PlayLand { .. } => 10.0,
            GameAction::CastSpell { object_id, targets, .. } => {
                let o = self.obj(*object_id);
                let mv = o.map_or(0, |o| o.mana_cost.mana_value()) as f32;
                let creature = o.is_some_and(is_creature);
                4.0 + 0.5 * mv
                    + if creature { 0.5 } else { 0.0 }
                    + targets.iter().map(|t| self.target(&TargetRef::Object(*t))).sum::<f32>()
            }
            GameAction::ActivateAbility { .. } => 0.5,
            GameAction::DeclareAttackers { attacks, .. } => {
                attacks.iter().map(|(id, _)| self.attack(*id)).sum()
            }
            GameAction::DeclareBlockers { assignments } => {
                assignments.iter().map(|(blocker, attacker)| self.block(*blocker, *attacker)).sum()
            }
            GameAction::MulliganDecision { choice } => match choice {
                MulliganChoice::Keep => {
                    let lands = self.lands_in_hand();
                    if (2..=5).contains(&lands) { 1.0 } else { -1.0 }
                }
                _ => 0.0,
            },
            GameAction::ChooseTarget { target: Some(t) } => self.target(t),
            GameAction::SelectTargets { targets } => targets.iter().map(|t| self.target(t)).sum(),
            GameAction::CancelCast => -5.0,
            GameAction::TapLandForMana { .. } | GameAction::ActivateManaSource { .. } | GameAction::SpendPoolMana { .. } => 0.1,
            _ => 0.0,
        }
    }

    /// Without knowing whether a spell helps or hurts its target, assume
    /// targets are hostile: prefer the opponent and their biggest creature.
    fn target(&self, t: &TargetRef) -> f32 {
        match t {
            TargetRef::Player(p) => {
                if *p == self.me { -1.0 } else { 1.0 + if self.opp_life <= 5 { 1.0 } else { 0.0 } }
            }
            TargetRef::Object(id) => match self.obj(*id) {
                Some(o) if o.controller != self.me => 1.0 + 0.3 * o.power(Reader::Outside).unwrap_or(0).max(0) as f32,
                Some(_) => -0.5,
                None => 0.0,
            },
        }
    }

    fn attack(&self, id: ObjectId) -> f32 {
        let Some(o) = self.obj(id) else { return 0.0 };
        let (p, t) = (o.power(Reader::Outside).unwrap_or(0) as f32, o.toughness(Reader::Outside).unwrap_or(0));
        if self.opp_blockers.is_empty() {
            return p + 0.5;
        }
        let dies = self.opp_blockers.iter().any(|&(bp, _)| bp >= t);
        let kills = self.opp_blockers.iter().all(|&(_, bt)| p as i32 >= bt);
        match (dies, kills) {
            (false, _) => 0.8 * p,
            (true, true) => 0.3 * p,
            (true, false) => -1.0,
        }
    }

    fn block(&self, blocker: ObjectId, attacker: ObjectId) -> f32 {
        let (Some(b), Some(a)) = (self.obj(blocker), self.obj(attacker)) else { return 0.0 };
        let (bp, bt) = (b.power(Reader::Outside).unwrap_or(0), b.toughness(Reader::Outside).unwrap_or(0));
        let (ap, at) = (a.power(Reader::Outside).unwrap_or(0), a.toughness(Reader::Outside).unwrap_or(0));
        let survives = bt > ap;
        let kills = bp >= at;
        match (survives, kills) {
            (true, true) => 3.0,
            (true, false) => 1.0,
            (false, true) => {
                let mv = |o: &GameObject| o.mana_cost.mana_value() as f32;
                0.5 * ap as f32 + 0.3 * (mv(a) - mv(b))
            }
            (false, false) => {
                if self.my_life <= self.incoming { 2.0 } else { -2.0 }
            }
        }
    }

    fn lands_in_hand(&self) -> usize {
        let Some(player) = self.view.players.iter().find(|p| p.id == self.me) else { return 0 };
        player
            .hand
            .iter()
            .filter_map(|id| self.obj(*id))
            .filter(|o| o.card_types.core_types.contains(&CoreType::Land))
            .count()
    }
}

fn is_creature(o: &GameObject) -> bool {
    o.card_types.core_types.contains(&CoreType::Creature)
}
