// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a61a8cf58ce1374a3.jsonl
// line 126, 2026-09-07T18:54:52.640Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/plan/bias.rs; version 1 of 1
// (scratchpad file, never committed)

// =======================================================================
// The plan as a prior
// =======================================================================

/// Which [`Line`] a step advances, decided from the `Step` alone.
///
/// **Read off the effect vocabulary, not by applying the step.** That is the
/// whole reason this is affordable: a `Take` node on Tikal 6 offers ~124
/// choices, and the alternative — apply, then re-derive `line_progress` — is
/// 124 `apply_step`s and 372 `days_to_reach` walks for one expansion. This is a
/// scan of at most eight `Effect`s per edge with no state touched at all.
///
/// The classification is deliberately *exactly* the inputs [`line_progress`]
/// reads, term for term. A prior that pointed at something the value function
/// does not reward would spend simulations proving itself wrong: the search
/// would visit the edge, get no credit for it, and have to unlearn the steer.
/// So raw blocks are **not** Construction here, for the same reason
/// `lines_do_not_share_inputs` asserts they are not Construction there — they
/// are already priced by `held`.
///
/// Returns a 3-bit mask rather than one line: a Chichen action is one skull
/// spent (`FillChichen`) *and* a temple step, and it is honestly both.
fn lines_advanced(step: &Step) -> u8 {
    let mut mask = 0u8;
    let mut mark = |l: Line| mask |= 1 << (l as u8);
    let effects = match step {
        Step::Take(c) | Step::Pity(_) if false => unreachable!(),
        Step::Take(c) => &c.0[..],
        _ => return 0,
    };
    for e in effects {
        match *e {
            // Skulls: what `Line::Skulls` counts is skulls in hand plus the
            // theology that keeps producing them, and a Chichen space is where
            // they turn into points.
            Effect::Res(Resource::Skull, n) if n > 0 => mark(Line::Skulls),
            Effect::FillChichen(_) => mark(Line::Skulls),
            Effect::AdvanceResearch(Science::Theology) => mark(Line::Skulls),
            // Construction: architecture, buildings, monuments -- the three
            // things `Line::Construction` reads. Blocks are not here.
            Effect::Build(_) | Effect::TakeMonument(_) => mark(Line::Construction),
            Effect::AdvanceResearch(Science::Architecture) => mark(Line::Construction),
            Effect::TempleStep(_, n) if n > 0 => mark(Line::Temples),
            _ => {}
        }
    }
    mask
}

/// Which lines a *placement* can serve, by gear.
///
/// Coarser than [`lines_advanced`] and deliberately so: a placement does not
/// commit to an action, it buys the option of one four rotations later. Uxmal
/// is left blank rather than marked as everything — its mirror space can reach
/// any gear, so "Uxmal serves all three lines" is the same statement as "no
/// opinion", and saying it the second way costs nothing.
fn lines_placed(step: &Step) -> u8 {
    let gear = match step {
        Step::Place(Placement::Gear(g, _)) => *g,
        _ => return 0,
    };
    match gear {
        // Skulls come off Yaxchilan and are cashed at Chichen, which also pays
        // a temple step for every skull it takes.
        Gear::Yaxchilan => 1 << (Line::Skulls as u8),
        Gear::Chichen => (1 << (Line::Skulls as u8)) | (1 << (Line::Temples as u8)),
        // Tikal 2 and 4 build; Tikal 5 climbs.
        Gear::Tikal => (1 << (Line::Construction as u8)) | (1 << (Line::Temples as u8)),
        // Palenque is corn and wood: it feeds every line and commits to none.
        Gear::Palenque | Gear::Uxmal => 0,
    }
}

/// How the plan steers PUCT.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiasWeights {
    /// Strength, in nats of prior per unit of the leading line's lead. Zero is
    /// the identity bias and must reproduce the unbiased search exactly.
    pub k: f32,
    /// Also steer `Step::Place`, by gear. Off by default because a placement
    /// commits to an option rather than to an action, and the two are worth
    /// measuring apart.
    pub place: bool,
    /// Below this lead the plan abstains entirely — no per-edge work at all.
    ///
    /// On day 0 every line reads zero and `max - mean` is exactly zero, so
    /// "which line am I on" has no answer and any steer is noise on a coin
    /// flip. This is also where most of the saving is: it is the opening, and
    /// the opening is where the tree is widest.
    pub min_lead: f32,
}

impl BiasWeights {
    pub const OFF: BiasWeights = BiasWeights {
        k: 0.0,
        place: false,
        min_lead: 0.02,
    };
}

/// [`PriorBias`] over [`Line`]: raise the prior on edges that advance the line
/// this player is already committed to, lower it on the ones that split the
/// commitment, and never remove anything.
///
/// # Why the multiplier has the shape it does
///
/// The plan's whole content is that progress should be **convex** — two
/// half-finished lines are worth less than one finished one — and [`focus`]
/// spends that as `max - mean` over the three lines. The prior is the same
/// statistic differentiated. Adding `d` to line `l` moves `max - mean` by
///
/// * `d - d/3 = +2d/3` when `l` is already the leader, and
/// * `-d/3` when it is not,
///
/// so **+2/3 and -1/3 are not tuned numbers**, they are the derivative of the
/// commitment term the evaluator is already paying, over three lines. The one
/// free parameter is `k`, which converts that into nats of prior.
///
/// The whole thing is scaled by the current lead. A position with no lead has
/// nothing to be loyal to, and pretending otherwise would steer on a tie.
///
/// # Why this cannot exclude a move
///
/// The weight is `exp(bounded)`, so it is strictly positive and PUCT's
/// exploration term still reaches every edge. What it *can* do at a node wider
/// than `max_edges` is change which edges the §2.6 cap retains, because
/// `node_for` sorts by prior before truncating — which is the one place a
/// prior really is an exclusion, and the reason `k` is swept rather than
/// assumed.
pub struct PlanBias {
    pub w: BiasWeights,
}

impl PlanBias {
    pub fn new(k: f32) -> Self {
        PlanBias {
            w: BiasWeights { k, ..BiasWeights::OFF },
        }
    }
}

/// Marginal effect on `max - mean` of advancing the leading line, and of
/// advancing one of the other two. Derived, not fitted: see [`PlanBias`].
const LEAD_SLOPE: f32 = 2.0 / 3.0;
const FOLLOW_SLOPE: f32 = -1.0 / 3.0;

impl crate::mcts::PriorBias for PlanBias {
    fn bias(
        &self,
        state: &GameState,
        _phase: Phase,
        mover: PlayerId,
        steps: &[Step],
        out: &mut [f32],
    ) {
        if self.w.k == 0.0 {
            return;
        }
        // Same fade as `focus`: in the last two days nothing that is started
        // finishes, and the only correct plan is liquidation.
        let left = LAST_DAY.saturating_sub(state.day) as f32;
        if left <= 2.0 {
            return;
        }

        // Three `line_progress` calls per node, not per edge. This is the whole
        // cost model: node-level plan, edge-level lookup.
        let f: [f32; 3] = std::array::from_fn(|i| line_progress(state, mover, Line::ALL[i]));
        let max = f.iter().copied().fold(0.0f32, f32::max);
        let mean = f.iter().sum::<f32>() / 3.0;
        let lead = max - mean;
        if lead < self.w.min_lead {
            return;
        }
        let leader = f.iter().position(|&x| x == max).unwrap_or(0) as u8;

        let s = self.w.k * lead * (left / LAST_DAY as f32).min(1.0);
        for (step, o) in steps.iter().zip(out.iter_mut()) {
            let mut mask = lines_advanced(step);
            if self.w.place {
                mask |= lines_placed(step);
            }
            if mask == 0 {
                continue;
            }
            // Any edge that touches the leading line counts as advancing it,
            // even when it also touches another: a Chichen skull is a temple
            // step too, and refusing to credit it for the line it is on would
            // be a worse reading than double-counting it.
            let slope = if mask & (1 << leader) != 0 {
                LEAD_SLOPE
            } else {
                FOLLOW_SLOPE
            };
            *o = (s * slope).exp();
        }
    }

    fn name(&self) -> String {
        format!(
            "plan-bias:k={}{}",
            self.w.k,
            if self.w.place { ":place" } else { "" }
        )
    }
}

/// The cheap, honest baseline the plan has to beat: apply each step, score the
/// result with a [`PlanEvaluator`], softmax.
///
/// This is `Priors::OnePly` with the plan-weighted evaluator underneath instead
/// of `eval::heuristic`, expressed as a bias so that the two can be measured on
/// the same footing — a bias multiplies whatever prior it is given, so
/// installing this over a uniform prior *is* a one-ply softmax and installing
/// it over `Priors::OnePly` is a re-score.
///
/// It exists to answer one question and is not meant to be shipped: is a
/// plan-aware prior better than simply asking the evaluator about every edge?
/// The costs are not comparable — this is `O(width)` applies and `O(width)`
/// full evaluations against [`PlanBias`]'s `O(width)` eight-element scans — so
/// a tie here is a loss for this one.
pub struct OnePlyBias {
    pub ev: PlanEvaluator,
    /// Softmax temperature, in points: `eval::heuristic`'s own scale.
    pub temp: f32,
}

impl crate::mcts::PriorBias for OnePlyBias {
    fn bias(
        &self,
        state: &GameState,
        phase: Phase,
        mover: PlayerId,
        steps: &[Step],
        out: &mut [f32],
    ) {
        let turn = state.current;
        let mut best = f32::NEG_INFINITY;
        for (step, o) in steps.iter().zip(out.iter_mut()) {
            let mut next = *state;
            // `done` is not threaded in: `PriorBias::bias` is not given it, and
            // it only matters at `PickWorker`, whose width is <= 7 and whose
            // edges this cannot tell apart anyway.
            let _ = crate::tree::apply_step(&mut next, phase, turn, 0, step);
            let s = self.ev.raw(&next, mover);
            best = best.max(s);
            *o = s;
        }
        // Shifted by the max: `raw` runs to ~200 points late and `exp(50)` is
        // not a number.
        let t = self.temp.max(1e-3);
        for o in out.iter_mut() {
            *o = ((*o - best) / t).exp();
        }
    }

    fn name(&self) -> String {
        format!("one-ply-bias:t={}", self.temp)
    }
}
