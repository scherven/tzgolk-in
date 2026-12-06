# Retrospective: Wingspan training, Dec 1–5 2026 (v*, c2*, c3*)

What we did, what told us something, what was wasted, and which
experiments would have got us to the real problem days sooner. The
game-independent part is in the repo root's `TRAINING_LESSONS.md`
("Investigating a plateau without a reference player").

Sources: `data.nosync/experiments/log.jsonl` (149 entries), `RUNS.md`,
`data.nosync/runs/*/xarena/` (margin against the outside net, per generation).

## 1. What happened, in order

| When | What | Result |
|---|---|---|
| Dec 1–2 | **Pre-run tiers** (T0, I4, Tier 1, Tier 2, night N1–N5): ~100 logged experiments. Heuristic bots, playout calibration, card dropout, early stopping, net size, LR, weight decay, value weight, batch, steps, games, teacher reservoirs, PUCT c, FPU, sims, Gumbel, q-normalisation. All 4-player, all sets, nets trained on frozen rollout-MCTS games, scored by win share against `mcts:200:rollout`. | Large effects: playout mix 0.5 (mix 0 was −17 centred points), 400 sims > 200, w128b3 is enough. Everything else within noise or small. |
| Dec 3 00:49 | **v2a**: 4 players, all sets, first full loop. 16 generations. | Improved (gen 12 beat gen 1 at 0.51, even = 0.25), but only 0.57 against rollout on a narrower set mix vs 0.785 on its own. No outside yardstick for 4p. |
| Dec 3 ~10:00 | **xarena**: bridge to bmboucher's 2-player core net, calibrated. | Our rollout MCTS at 2000 sims loses 75–91. First time we had a measure that did not saturate. |
| Dec 3 11:55 → Dec 4 09:00 | **c2a → c2b → c2c → c2d**: 2p core. sims 400; bigger net + `value_q` 0.5 + 6000 games; then 12 000 games + whole-history window. 29 generations. | Margin vs their net −38 → −19 by gen 7 (c2b). **Then flat at −17…−21 for 22 generations** (CI ±4). Win share vs rollout hit 0.9–1.0 by gen 5 and stopped saying anything. |
| Dec 4 09:00 | Tuck diagnosis on c2d. | We lose 8.6 of 19 points on tucked cards. Blamed the greedy3 playout. |
| Dec 4 09:00 → Dec 5 10:28 | **c3a–c3e**: greedy playout weakened (xp), sampling all game, ε-exploration + 800 sims, uniform bootstrap, hand-written then learned plans. Up to four runs at once. | All converged to −19…−25. Best ever: c3a gen 6, −16.5. None out of the rut. |
| Dec 4 | Rut origin, style profile, deep-search probe, hand-written plans. | Habits are already in the random-rollout bootstrap (not greedy3). Deeper search does not move toward their play; single-move swaps gain ~0. Imposed plans all lose. |
| Dec 5 11:22–12:43 | **Handover** + round-1 ablation + value check on c3b gen 9. | Round 1 incl. setup = ~9–11 of 18.7 points; no single decision kind explains it (a coherent opening). Score head predicts their final score 24–37 too low: it only knows self-play levels. |
| Dec 5 ~12:50 | Compared value targets. | Ours: `0.7·win + 0.3·softmax(score/8)`. Theirs: final margin. → `TRAINING_LESSONS.md`. |
| Dec 5 13:10 | **c4a**: margin target, from scratch. | Running; first xarena result pending. |

Compute picture: the ceiling (~−17 to −19) was reached on Dec 3 afternoon.
Roughly 40 hours of wall clock after that, often with three or four runs
sharing the machine, did not move it beyond noise.

## 2. What we did wrong

### Tuned from the bottom of the stack up

What decides how good a self-play agent gets, from most to least leverage:

1. **Objective** — what the value head is trained to predict.
2. **Data distribution** — bootstrap agent, exploration, opponents.
3. **Search** — sims, playouts, PUCT.
4. **Net** — size, architecture.
5. **Optimiser** — LR, weight decay, steps, batch, window.

The pre-run tiers spent most of their budget on 4 and 5, some on 3, none on 1.
The c2 runs changed 3, 4 and 5. The c3 runs changed 2. Level 1 was touched
last, on day 5, and it was a one-line change. The objective was never treated
as a hyperparameter; it was inherited from the Tzolk'in setup without a check.

### Measured against something that stopped measuring

- Win share against `mcts:200:rollout` was the yardstick for every pre-run
  experiment and the gate's anchor. It read 0.9–1.0 from generation 5 of c2a
  while the net was still 26 points behind a real opponent. Every attributable
  result from Dec 1–2 is a result about beating a weak opponent.
- Without the outside net we would have believed c2d was close to done.
- Win share is also a coarse statistic: it hides a 5-point gain inside a
  lost game, which is the same blindness the value target had.

### Tuned on the wrong game first

v2a (4 players, every expansion) was the hardest configuration: the most
noise per game, the most card variety, no outside reference. The 2-player
core net c2c gen 14 later beat v2a gen 16 in 4-player core games (0.645 vs
0.445 against rollout). The simple configuration gave both a better net and a
usable benchmark.

### Kept generating games after the metric went flat

c2c and c2d ran 22 generations at the plateau. c3a–c3e then started four new
runs, each changing one thing about exploration, before we knew where the
points were lost. A new run costs ~1 h per generation and needs 5–10
generations to say anything. Diagnostic experiments on an existing net cost
minutes to an hour.

### Guessed the cause before localising it

- The tuck gap (a score category) led straight to a culprit (greedy3 playout),
  and c3a was launched on that guess. The rut-origin test then showed the
  habits were already in the random-rollout bootstrap. The test took under an
  hour; the run it would have prevented took most of a day.
- The handover experiment (who plays which rounds) is what localised the
  problem. It needs nothing but an existing net and another agent, and it
  could have been run on Dec 3 afternoon.

### Treated the plateau as an exploration problem when it was a signal problem

The c3 runs all assumed self-play could not *find* the better strategy. The
deep-search probe and the plans experiment both pointed the other way: when
shown the better play, our value head did not *prefer* it. That is a
statement about what the value head was taught, which is the target.

## 3. Experiments that were actually useful

| Experiment | What it told us | Keep using? |
|---|---|---|
| Playout mix, sims (T2, N4) | Search settings with big effects (±10–17 points) | Yes, early, on the real metric |
| xarena vs outside net | The only non-saturating measure; showed the plateau | Only where one exists |
| v2a head-to-head (gen 12 vs gen 1/6) | Whether the gate's accepts are real progress | Yes, every run |
| c2-size / value_q offline sweep | Retraining on existing replay answers net questions in an hour without a new run | **Yes — the cheapest A/B we have** |
| Score-breakdown gap (tuck) | Which category loses points | Yes, but as a pointer, not a cause |
| Style profile / rut origin | The style is fixed by the bootstrap and self-reinforces | Yes |
| Deep-search probe | The gap is not a search-depth problem | Yes |
| Hand-written plans | Imposing a strategy on a net that does not value it loses | Once |
| **Handover / round ablation** | Which phase of the game loses the points (round 1) | **Yes — first diagnostic at any plateau** |
| **Value calibration (value-check)** | The heads only know self-play score levels | **Yes — first thing to check** |
| Replay compression, speed work | 7 GB → 0.16 GB per 2 gens; half the bench time | Ops, kept |

Not useful, or not useful yet: most of N1 (LR, wd, batch, steps, dropout,
size: within noise), Gumbel and q-normalisation (worse), early stopping
variants, teacher reservoirs (N2: worse), explore_eps / forced playouts /
800 sims (c3c), uniform bootstrap (c3d), learned plans (c3e) — the last three
may matter once the target is right, but under the blended target they could
not show it.

## 4. Experiments that would have saved the time

Each of these needs only an existing net and its replay, and takes an hour or
less.

1. **Target audit before the first run (10 minutes).** Histogram of final
   margins in bootstrap games; what fraction of value targets fall where
   `softmax(score/8)` has flattened (|margin| > ~20); how much of the target's
   variance is the win bit. If most of the target is one bit, the net cannot
   learn "lose by less".
2. **Offline target A/B (1 hour).** Retrain on c2c's replay with the margin
   target, everything else fixed, and play it against the blended net. The
   sweep tooling for this existed on Dec 3 at 15:00 (`size_sweep.sh`).
3. **Calibration on off-policy games (30 minutes).** Predicted vs realised
   margin on games played by agents other than the net itself (heuristic bots,
   high-sim search, forced strategies). A head stuck at self-play levels shows
   up immediately.
4. **Handover against a stronger version of ourselves (1 hour).** Same as the
   handover experiment, with `net + 10× sims` as the other agent instead of
   their net. Localises where search beats the net, i.e. where the net is
   weakest. No outside net needed.
5. **Search amplification gap (30 minutes).** Margin of net@2000 sims vs
   net@200. Large: the policy lags its own search, keep training. Small, while
   a real opponent still beats us: the value head is wrong about which
   positions are good — look at the target and the data, not at search.
6. **Cross-play of independent runs.** c3d (uniform bootstrap) against c3a,
   and later c4a against c3a. Two runs that reached different styles and
   different strength are the teacher-free evidence that there are basins.
7. **Absolute score sanity check.** Our self-play averaged ~73 points in
   2-player core. Experienced human players commonly report scores in the
   high 80s to 100+ (check a source before relying on the exact figure). A
   domain fact like that says "far from strong" without any net.

## 5. How the important ideas were reached, and how to reach them sooner

**Margin target.** Chain: score gap by category (tuck) → wrong culprit
(greedy playout) → habits predate greedy (bootstrap) → exploration variants
all fail → deep search keeps our choices (not search) → handover puts half
the gap in round 1 → no single decision kind (a coherent opening) → value
check: the score head is stuck at self-play levels → compared value targets.
Sooner: steps 1–3 of section 4 get there directly. A coherent opening that
pays off three rounds later is worth a few points in a game that is usually
lost or won by more; under `0.7·win + saturated softmax` those points move
the target by almost nothing, so neither the net nor search can learn the
opening. (c4a tests this; treat it as the leading hypothesis, not a result.)

**Long-term planning.** Chain: deep-search probe (single swaps gain ~0, the
gap is a whole strategy) → plans experiments (imposed plans lose; learned
plans need a value that rewards them) → handover (the opening). Sooner:
any game where the score comes from an engine built early has this shape.
Ask at design time: "which early decisions only pay off rounds later?" and
build the handover-by-round measurement before the first long run.

**Bootstrap basin.** Chain: c3a in the same rut as c2d → rut origin traced
to random rollouts. Sooner: profile the style of the bootstrap agent and of
gen 1 at the start of every run. Rollout evaluators (random or greedy)
systematically undervalue delayed payoffs, so they seed a short-horizon
style that self-play then reinforces.

## 6. Open items

- c4a uses `beta=1 temp=25`, i.e. target `sigmoid(margin/25)`: still a
  squash, though a mild one inside the usual range (±30 → 0.23–0.77). If c4a
  plateaus, try a linear scaled margin before anything else.
- c4a also drops `value_q` (bootstrapping from root value), which was the
  one value-side change that clearly helped in c2. Re-add it as a margin-space
  blend of root value and realised margin once c4a has a baseline.
- Run section 4's items 4–6 on c4a as the first teacher-free trial of the
  playbook, and compare their verdicts with what xarena says.
