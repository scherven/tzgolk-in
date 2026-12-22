// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a443ddff75102dbb9.jsonl
// line 147, 2026-09-07T22:41:11.524Z (UTC); written by heredoc to /tmp/plan_price_block.rs; version 1 of 1
// (scratchpad file, never committed)
// =======================================================================
// The plan as a price
// =======================================================================

/// Which temple this player is actually climbing, or `None` when nothing
/// separates them.
///
/// [`Line::Temples`] deliberately folds `max` over the three tracks, which is
/// the right statistic for *how far along* the line is and throws away the one
/// fact a prior needs: **which** track. The prizes invert between the ages —
/// brown pays 6 then 2, yellow 2 then 6 (`data/temples.rs`) — so "climb a
/// temple" is not one plan but three, and two of them are wrong on any given
/// day.
///
/// Ties abstain rather than picking the first. On day 0 every player stands on
/// `STARTING_STEP` of all three, every share is 0, and an argmax there is a
/// coin flip dressed up as a plan.
pub fn temple_target(g: &GameState, p: PlayerId) -> Option<Temple> {
    let age = next_scoring_age(g)?;
    let mut best = Temple::Brown;
    let mut best_v = f32::NEG_INFINITY;
    let mut tied = false;
    for &t in Temple::ALL.iter() {
        let v = temple_share(g, p, t, age);
        if v > best_v + 1e-6 {
            best_v = v;
            best = t;
            tied = false;
        } else if (v - best_v).abs() <= 1e-6 {
            tied = true;
        }
    }
    if best_v <= 0.0 || tied {
        None
    } else {
        Some(best)
    }
}

/// What one step on `t` is worth to the plan at `age`, in points of eventual
/// prize.
///
/// # Why this is not what the gradient measures
///
/// `eval::temple_outlook` prices a step by what it changes **today**:
/// `temple_points` is the majority prize, so a step that does not overtake
/// anybody moves it by exactly zero. A player three steps below the top of
/// yellow on day 16 is on the only climb that pays at day 27, and the gradient
/// reads that climb as worthless until the step that actually passes someone.
/// That is not a bug in `eval` — a one-step difference is what a gradient *is*
/// — but it is the one place a plan has strictly more to say.
///
/// [`temple_share`] is linear in the step, so its derivative is a constant per
/// temple per age: prize over climbable steps. Brown pays 1.20 points a step in
/// age 1 and 0.40 in age 2; yellow 0.29 then 0.86. No state is touched.
pub fn plan_temple_step(t: Temple, age: u8) -> f32 {
    let d = &crate::data::temples::TEMPLES[t.idx()];
    let top = (d.steps - 1) as f32;
    let base = crate::data::temples::STARTING_STEP as f32;
    let prize = if age == 1 { d.age1_prize } else { d.age2_prize } as f32;
    prize / (top - base)
}

/// Where the 21 numbers in an [`EffectPrice`] come from.
///
/// The three arms differ **only in the three temple entries**. That is the
/// whole experiment: 18 of the 21 prices are held at the gradient's own values,
/// so the difference between arms is exactly the claim being tested and not a
/// second, differently-tuned price table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PriceSource {
    /// `eval::heuristic`'s local gradient and nothing else: the baseline the
    /// generation agent measured at 16 ns an edge and 0.057 points of regret.
    Gradient,
    /// The gradient plus [`plan_temple_step`] on **all three** temples. Knows
    /// the age inversion; does not know which temple is this player's.
    ///
    /// The control that isolates the naming: without it, an arm that beat
    /// [`PriceSource::Gradient`] could be winning on the prize schedule alone,
    /// which `temple_outlook` half-knows already.
    PlanFlat,
    /// The gradient plus [`plan_temple_step`] on the [`temple_target`] only.
    /// `PlanNamed - PlanFlat` is exactly "naming the temple".
    PlanNamed,
}

/// A prior over a `Take` node's edges built on [`EffectPrice`], with the temple
/// axis optionally supplied by the plan instead of by the gradient.
///
/// # Why a price and not an evaluation
///
/// `effect.rs` resolves every value at generation time, so a `Choice` is
/// already a summary of what it does and can be priced by a dot product with no
/// state copy. That is the difference between 16 ns an edge and the 123 ns an
/// `apply_step` plus `eval::heuristic` costs — and at a node 2,293 edges wide it
/// is the difference between a prior and a second search.
///
/// # Where the cost actually is
///
/// The dot product is free; the **gradient is not**. Filling `EffectPrice` is
/// 17 `eval::heuristic` calls against the position, and `PriorBias::bias` is
/// handed a node rather than a turn, so unlike `movestats`'s `Gradient` there is
/// nowhere here to amortise it over the turn's other nodes. `min_edges` is what
/// keeps that honest: a three-edge node is resolved by three simulations
/// whatever its prior says, and the median searched width is 3.
pub struct PricedBias {
    pub source: PriceSource,
    /// Softmax temperature, in points — `eval::heuristic`'s own scale.
    pub temp: f32,
    /// Points per step of climb credited to the plan's temple. Zero reduces
    /// every arm to [`PriceSource::Gradient`], which is the identity test.
    pub w: f32,
    /// Do not spend 17 `heuristic` probes on a node narrower than this.
    pub min_edges: usize,
}

impl PricedBias {
    pub fn new(source: PriceSource, w: f32) -> PricedBias {
        PricedBias {
            source,
            temp: 4.0,
            w,
            min_edges: 8,
        }
    }

    /// `EffectPrice` filled from `eval::heuristic`'s local gradient: probe `+1`
    /// of each axis against the position and take the difference.
    ///
    /// The five card- and space-naming effects are constants rather than
    /// probes, scaled by the probed price of one point so both halves of the
    /// sum are in the same units. `movestats` measured probing them per card at
    /// 0.005 points of regret in the first 32 edges for 26% more per edge.
    pub fn gradient(g: &GameState, p: PlayerId) -> EffectPrice {
        let base = eval::heuristic(g, p);
        let pr = |e: Effect| {
            let mut probe = *g;
            crate::effect::Choice::one(e).apply(&mut probe, p);
            eval::heuristic(&probe, p) - base
        };
        let points = pr(Effect::Points(1));
        EffectPrice {
            corn: pr(Effect::Corn(1)),
            res: std::array::from_fn(|i| pr(Effect::Res(Resource::ALL[i], 1))),
            points,
            temple: std::array::from_fn(|i| pr(Effect::TempleStep(Temple::ALL[i], 1))),
            science: std::array::from_fn(|i| pr(Effect::AdvanceResearch(Science::ALL[i]))),
            unlock_worker: pr(Effect::UnlockWorker),
            free_worker: pr(Effect::FreeWorker(1)),
            worker_discount: pr(Effect::WorkerDiscount(1)),
            // In points, times the probed price of a point. A building is ~3
            // points on the pad, a monument ~6, a Chichen head 4-13.
            palenque_tile: 1.5 * points,
            burn_wood: 1.0 * points,
            fill_chichen: 6.0 * points,
            build: 3.0 * points,
            monument: 6.0 * points,
        }
    }

    /// The gradient, with the temple axis adjusted by the plan.
    pub fn price(&self, g: &GameState, p: PlayerId) -> EffectPrice {
        let mut e = PricedBias::gradient(g, p);
        if self.w == 0.0 || self.source == PriceSource::Gradient {
            return e;
        }
        let Some(age) = next_scoring_age(g) else {
            // Past the last payout a step buys nothing the plan can spend, and
            // the gradient's resource-day reading is the only true one left.
            return e;
        };
        let target = temple_target(g, p);
        for (i, &t) in Temple::ALL.iter().enumerate() {
            let credit = match self.source {
                PriceSource::Gradient => continue,
                PriceSource::PlanFlat => true,
                PriceSource::PlanNamed => target == Some(t),
            };
            if credit {
                e.temple[i] += self.w * plan_temple_step(t, age);
            }
        }
        e
    }
}

impl crate::mcts::PriorBias for PricedBias {
    fn bias(
        &self,
        state: &GameState,
        _phase: Phase,
        mover: PlayerId,
        steps: &[Step],
        out: &mut [f32],
    ) {
        if steps.len() < self.min_edges {
            return;
        }
        // `Choice` is the only thing `EffectPrice` can read, and a node's edges
        // are homogeneous by phase: a `Take` node is all `Take`, a `Placing`
        // node is `Place`s plus a commit edge. So this either prices every edge
        // or abstains, and never mixes a priced weight with an unpriced 1.0.
        if !steps.iter().all(|s| matches!(s, Step::Take(_))) {
            return;
        }
        let price = self.price(state, mover);
        let mut best = f32::NEG_INFINITY;
        for (step, o) in steps.iter().zip(out.iter_mut()) {
            let Step::Take(c) = step else { unreachable!() };
            let v = price.choice(c);
            best = best.max(v);
            *o = v;
        }
        // Shifted by the max before exponentiating, as `mcts::one_ply` is: a
        // priced choice runs to tens of points and `exp` of that is not a
        // number.
        let t = self.temp.max(1e-3);
        for o in out.iter_mut() {
            *o = ((*o - best) / t).exp();
        }
    }

    fn name(&self) -> String {
        format!(
            "priced:{}:w={}:t={}",
            match self.source {
                PriceSource::Gradient => "grad",
                PriceSource::PlanFlat => "flat",
                PriceSource::PlanNamed => "named",
            },
            self.w,
            self.temp
        )
    }
}

