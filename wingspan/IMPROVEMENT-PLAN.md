# Wingspan training: proposal (final, attribution-first)

## TL;DR: top 5, in order

1. **F1: fix card-dropout scaling.** One Python line; may explain part of the "memorization" and the gen2 collapse.
2. **V1: make the value head learn, not memorize.** Per-game weighting, a real val/test split, per-head early stopping.
3. **F3: train on several generations.** Multi-generation window plus a permanent bootstrap reservoir.
4. **I4: heuristic playouts.** Testable on day 1 with no net; improves the mix leaves and the bootstrap teacher, but carries a bias risk.
5. **F4: gate hygiene.** Warm-start from best, SPRT gate. Today rejected nets keep seeding training.

Every change is a default-off flag, judged on frozen data and a fixed panel against thresholds stated in advance (§2).

**Facts (checked in code):**
- Holdout is whole games, `uid % 20 == 0` (replay.py:96).
- The holdout is one fixed sample of 2,048 records, about 110 games (train.py:173). The same sample both picks the checkpoint and reports the result.
- Early stopping has a floor, `step >= steps//4` (train.py:226); gen1's best step was exactly 750.
- Validation runs in `eval()`, with no card dropout, so it sees what inference sees.
- Arena deals are paired (`seed*7919 ^ block`), but the player seed includes `tid` (arena.rs:100).
- Self-play seeds include `now_secs`, so datasets are reproducible only from their recorded per-game seeds.
- The all4 nets and replay are deleted, so every baseline is re-made.

## 1. Ideas

### Top 5

**F1. Card-dropout scale mismatch.**
- **Mechanism.** train.py:78-81 masks 50% of the card rows in a summed embedding with no 1/(1-p) rescale, and there is no norm after the stem (model.py:57-59). At inference the net sees about 2x the card signal it saw in training.
- **Fix.** Rescale the surviving rows during training. This is Python-only; Rust `nn.rs` and the export are unchanged. Second arm: a LayerNorm after the stem (needs Rust and parity work).
- **Attribution.** Tier 1, old vs rescale. Then take an old-code net trained on D_roll and re-score test value CE with card embeddings ×0.5. If that alone brings value CE under ln4, the memorization diagnosis was partly this bug. (The gen1/gen2 nets are deleted, so they cannot be checked.)

**V1. Value overfitting at the source.**
- **Cause.** About 300 correlated records share one outcome, and the card set fingerprints the game.
- **Changes**, each its own flag:
  - (a) Value loss weighted by 1/records_in_game, or only k=8-16 value positions per game.
  - (b) Cheap value-only records from many more games, at full_prob about 0.1.
  - (c) A val split (≥500 games) for early stopping and a disjoint test split (≥2,000 games) for reporting; no floor; best step chosen per head, or an EMA/frozen value head.
- **Attribution.** Tier 1 test value CE against two references: ln4, and a logistic model on current score alone. A useful value head must beat the score-only model.

**F3. Window shorter than one generation.**
- **Problem.** 700k records is about 2,200 games, fewer than the 3,000 games per generation. So gen2 saw only gen1's games, and the bootstrap generation (g0000) gets pruned.
- **Fix.** A window counted in games covering 4-5 generations, plus a permanent reservoir whose batch share decays from 30% to 10%. Never prune replay: disk now allows keeping every generation (outside iCloud), which leaves window length a training choice (try 4 vs 8 generations in Tier 3) and keeps old data available for later offline re-checks.
- **Attribution.** Tier 1 proxy: train on D_roll/D_net mixes and test on D_net-test. The real effect only shows in Tier 3.

**I4. Heuristic playout policy.**
- **Problem.** Random players score about 50 pts, so mix-0.5 leaves and bootstrap value targets come from absurd games.
- **Heuristic, exactly.** At each ChooseAction:
  - With probability ε (0.25), pick at random.
  - Otherwise play the affordable bird with the most points.
  - Else, if the hand holds a bird that cannot be paid for, gain food.
  - Else, from round 3 on, lay eggs if there is space.
  - Else draw.
  - Sub-decisions stay uniform.
- **Risks:**
  - Leaf values inherit the heuristic's blind spots (tuck/cache engines, bonus cards, round goals). Search and the bootstrap net would then undervalue those lines.
  - What helps MCTS is low leaf *bias*, not playout strength (the simulation-balancing result).
  - Opponents get modelled as greedy.
  - The per-playout cost is unmeasured.
- **Attribution.** Tier 2, no net needed:
  - Arena: `rollout` vs `rollout,playout=greedy` with ε∈{0.25, 0.5}, at equal and at time-calibrated sims.
  - Calibration check: on 500 test positions, compare the mean of 64 playouts per policy with the realised outcome (bias and variance).
  - Keep only on an arena gain; the calibration explains the result but does not decide it.

**F4. Gate drift.**
- **Problem.** The threshold equals the null (0.25), so an equal net passes about half the time. Training also warm-starts from the newest net even after a rejection (ladder.py:294).
- **Fix.** Warm-start from best; SPRT gate (H0 0.25, H1 0.29).
- **Attribution.** A Tier 3 flag; it can show only large effects.

### Next tier

- **I3. Smaller net early (width 128, 3 blocks).** About 2-4x cheaper to run and less able to memorize. Judge it by Tier 1 loss, then by a Tier 2 arena at time-calibrated sims.
- **I5. Search that improves on the prior.**
  - Utility gaps between sibling moves are 0.01-0.05 at c=1, and a mix-0.5 playout has an SD of about 0.35. Lowering c alone would chase noise, so do this after I4/V1 reduce leaf variance.
  - First sweep c∈{0.25, 0.5, 1}. Then run a 2x2 of Q-normalisation × Gumbel root, since the two interact.
  - Completed-Q targets change the record format, so they need regenerated data.
- **I6. Spend search where it matters.** Full search only on high-entropy decisions; skip recording when the prior's top move exceeds 0.95. Judge on a time-calibrated arena and games/h.
- **I7. Throughput.**
  - Batched inference: about 2x (TRAINING.md §7). Output-identical, so it needs a parity check, not an arena.
  - Subtree reuse: about 1.3x. It changes play, so it goes through Tier 2.

### Demoted

- **F6. Opponent-node priors** (mcts.rs:532-540): prior mass can exceed 1. The bug is real but probably second-order; check it in Tier 2.
- **I2. Factorised card embeddings.** Try only if value still memorizes after F1+V1.
- **CARD_CAP=384 truncation.** Count it in Tier 0; act only if it exceeds 1%.
- **Deep-search label set.** Use it only as a diagnostic for root-selection variants at a fixed evaluator. It favours searchers like the labeller, and the labels themselves are noisy.

## 2. Attribution design

**Plumbing.**
- Each change is a flag whose default is the old behaviour.
- Every ledger and train row records the resolved config, commit, binary hash, dataset id and seeds.
- `data.nosync/experiments/log.jsonl` gets one row per experiment: hypothesis, flag, baseline id, tier, metric, n, result, 95% CI, the **pre-registered** threshold, and the decision.
- F5: drop `tid` from the arena player seed, so each game is reproducible.

**Frozen data and disk.** Assumptions: 3,760 B/record; rollout MCTS at all sets runs about 5-7k games/h at full_prob 0.5 (2-3x the 2,400/h of mix-0.5 self-play), and faster at lower full_prob.

| set | games | full_prob | rec/game | disk | time |
|---|---|---|---|---|---|
| D_roll (train + 500-game val) | 20,000 | 0.25 | ~160 | 12.0 GB | ~2-3 h |
| D_roll-test (disjoint) | 2,000 | 0.25 | ~160 | 1.2 GB | ~20 min |
| D_net + D_net-test | 8k + 2k | 0.25 | ~160 | 6.0 GB | ~3 h |
| bootstrap reservoir | 20,000 | 0.25 | ~160 | 12.0 GB | 3-6 h (greedy playout cost unknown) |
| loop replay, every generation kept | 1,500/gen | 0.5 | ~320 | 1.8 GB/gen | in loop |

**Budget: ~197 GB free.** The frozen sets total about 31 GB. Keeping every generation adds 1.8 GB per generation, so roughly 90 generations fit (about 4 days of loop) before anything has to be pruned. Have the watchdog alert at 30 GB free. Disk is no longer binding; **generation time is.** That is why the frozen sets stay at full_prob 0.25: more, shorter-recorded games give more independent outcomes per CPU-hour than more records per game. All data lives in `data.nosync`.

**Panel (fixed seeds).**
- (a) Test value and policy CE.
- (b) Raw policy vs 3 random players, 2,000 blocks. Takes minutes, SE ≈ 0.005, and caught gen2 (0.556 → 0.406).
- (c) `mcts:200:NET` vs the rollout anchor.
- (d) Head-to-head vs the reference net.
- Re-run (c)/(d) on a **fresh seed** before a final claim, because choosing changes on fixed deals overfits to them.

**Noise.**
- Measured per-block SD of win share (4-game blocks): σ_b ≈ 0.23. At 100 blocks, random-vs-random gave ±0.045 and gen1-vs-gen2 policy gave ±0.052. The old gate's ±0.05 at 50 blocks was optimistic.
- 95% CI half-width ≈ 0.45/√B: 0.064 at 50 blocks, 0.045 at 100, 0.032 at 200, 0.023 at 400.
- Blocks for 80% power at two-sided 5%: B ≈ (2.8·σ_b/Δ)².

| Δ | blocks | net-vs-net time |
|---|---|---|
| 0.05 | ≈170 | ~30 min |
| 0.03 | ≈460 | ~75 min |
| 0.02 | ≈1,040 | ~3 h |

  Timing basis: about 1,500 games/h at all sets (the core arena's 3,500/h ÷ 2.3); rollout-only arenas run about 2x faster.
- **Metrics.**
  - Primary: per-block mean **utility** (0.7 win share + 0.3 softmax(score/8), computed from the arena rows). It is the training objective and has lower variance than win share alone.
  - Screen on centred score. In gen1-vs-gen2 its effect/SD was 0.96 against 0.62 for win share, so it needs about 2.4x fewer blocks.
  - Never keep a change that raises score but lowers win share.
- Always run A vs B head-to-head. Comparing each against a third agent about doubles the variance. Use SPRT with bounds fixed in advance.

**Tiers.**

| Tier | Varies | Cost/arm | Ideas |
|---|---|---|---|
| 0 Diagnostics | nothing | minutes | CARD_CAP, KL(visits‖prior), I4 calibration |
| 1 Offline train | trainer flag; D_roll and val/test fixed | minutes × 3 paired seeds | F1, V1, I3-loss, F3-proxy |
| 2 Fixed-net arena | agent-spec flag | 0.5-3 h | I4, I3, I5, I6, F6, mix, subtree reuse |
| 3 Loop | loop flags | ~1 h/gen | F3, F4, opponent diversity |

**Decision rules.**
- **Tier 1.** Paired seeds (same init and batch order across arms). Keep a change if:
  - all 3 paired differences have the same sign;
  - the mean beats the pre-stated δ (for example 0.01 nats of value CE);
  - panel (b) does not regress.
- **Loss alone never decides.** A Tier 1 keeper must also win a Tier 2 arena with its net.
- **Tier 2: time-calibrated, not wall-clock.** Bench ms/decision per arm, then run an equal-sims arena at the sims counts that equalise time (for example 200 vs 320). That is reproducible, while wall-clock play under varying load is not. Report equal-sims results too, but decide on the calibrated ones.

**Confounds.**
- **Offline to on-policy transfer.** D_roll targets are uniform-prior rollout visits and rollout-player outcomes. Re-run the Tier 1 leave-one-out on D_net; a reversal means the change is "not attributable".
- **Mix masking.** At mix 0.5, half of every leaf is a playout. Test value-side changes at mix ∈ {0.5, 0.25}.
- **Leakage.**
  - Val (early stop) and test (reporting) splits are disjoint.
  - Test data comes from separate runs with distinct per-game seeds.
  - Arena games are never recorded.
  - Card-set similarity can still leak, so also report CE on a low-overlap test subset.
- **Retuning.** V1, I3 and I4 shift the best mix and c. Sweep those once, after the Tier 1 stack and I4 settle, not after each change.

**Interactions.**
- Stack changes greedily in §3 order; each log row names its predecessor.
- For expected interactions (F3×V1, Gumbel×Q-norm, I4×c), run a 2x2 on shared seeds and blocks. The interaction SE is 2x a main effect's SE, so resolving it takes about 4x the blocks, or settle for detecting only large interactions.
- Report effects in both orders. If the verdict flips with order, credit the *pair* and keep both or neither.
- Run a leave-one-out ablation at the end of each tier.

## 3. Order of work

1. **Plumbing + F5**, with D_roll and D_roll-test generating in the background.
2. **Tier 0**, plus I4: implement it, run the calibration check, then the rollout-vs-greedy arena. It needs no net; run it after D_roll finishes, since both use all cores.
3. **Tier 1:** F1 → V1(c) → V1(a) → V1(b) → I3 → F3-proxy, then leave-one-out. This produces the reference net.
4. **Tier 2:** I5 (c sweep, then the 2x2), I6, the mix sweep, F6 and subtree reuse. I7 batching proceeds in parallel.
5. **Loop.**
   - Setup:
     - the stack from Tiers 1-2;
     - a 20k-game reservoir bootstrap;
     - a 4-generation window, with all replay kept (no pruning);
     - 1,500 games per generation;
     - steps tied to new data (4-8 samples per new record);
     - SPRT gate with warm start from best.
   - The panel runs every generation.
   - Success: anchor utility and raw-policy score rise for ≥5 generations, and anchor win share beats gen1's 0.302 by generation 2-3.
   - Freeze D_net and re-check Tier 1 on it.
   - F4 and opponent diversity (about 20% older-net or rollout seats) get later short runs. With n=1, only large effects are attributable.

## 4. Checking progress from a phone

A private claude.ai artifact, **"Wingspan training"**, that opens on a phone.

- **What it shows:**
  - a stage progress bar for the current generation;
  - whether the supervisor is alive, and free disk;
  - per-generation panel rows: anchor utility and win share, raw policy vs random, head-to-head, test value CE;
  - sparklines of the anchor and raw-policy curves;
  - the experiment log: each change, its tier, its measured effect with CI, and kept or dropped.

  So "what gave which improvement" is readable there too.
- **Data path.** `tools/progress.py --json` emits one snapshot document, and the page renders from the artifact's `db` store, live, through `onSnapshot`.
  - A scheduled Claude check-in, every 30-60 min while a run is active, runs `progress.py --json` and writes the snapshot. That check-in also notices a dead supervisor or watchdog, restarts it, and puts an alert line on the page.
  - Costs: a few tokens per check-in, and the Mac must be awake (caffeinate already handles idle sleep).
- **Zero-token alternative, to try first.** If the artifact's `files` capability can read this project's files from the phone, `progress.py` writes `data.nosync/runs/RUN/snapshot.json` and the page reads it directly, with no check-ins. It depends on project-file access from the phone; verify that once, before relying on it.
