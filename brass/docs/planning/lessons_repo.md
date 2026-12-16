# Lessons from Tzolk'in and Wingspan self-play, checked against the evidence, for Brass

Scope: what the repo's written record says, checked against run logs, the experiment log, ladder
status files and git history. Paths are relative to `/Users/simonchervenak/Documents/GitHub/tzgolk-in/`
unless absolute.

Primary evidence used:
- Wingspan experiment log: `wingspan/data.nosync/experiments/log.jsonl` (167 entries, each with hypothesis, metric, CI and decision)
- `wingspan/RUNS.md` (including the uncommitted diff), `reports/Overnight PPO results 2026-12-06.md`
- Tzolk'in ladder: `rs/data.nosync/loop/status.json`, `rs/data.nosync/loop/*.log`, `final-races.log`
- `rs/docs/FINDINGS-net.md`, `FINDINGS-mcts.md`, `OVERNIGHT.md`, `FINAL-LADDER.txt`
- Memory notes in `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory/`
- git log (265 commits)

Evidence grades used below:
- **Strong**: paired arena or external benchmark with a CI, or replicated.
- **Moderate**: a single measured result, or confounded.
- **Anecdotal**: asserted in docs without a matching measurement.

---

## 0. The two projects in one paragraph each

**Tzolk'in** (4 players, `rs/`, Sep 2026). Nearly perfect information: the only hidden state is the deck. Turns are long and factored into sub-decisions. The history ran in three stages:
1. **Weeks of hand-tuned heuristic plus MCTS work.** The champion was `mcts:8192:heuristic:deeper`, +9.21 over `heuristic:full` (`rs/docs/FINAL-LADDER.txt`).
2. **A supervised net trained on 7,793 of the champion's self-play games** (`p2000`). Blended 50/50 with the heuristic at the leaf, it beat the champion by +13.6 at 8,192 sims (commit `2105d81`, `FINDINGS-net.md` N45).
3. **An AlphaZero-style ladder**, run unattended under launchd by `tools/train_forever.py`: 4 SMALL generations, then 4 MAIN generations, over about 11 days. It converged at `genm0004`: +9.80 over `p2000`, +21.81 over the old champion and +31.48 over greedy (`rs/data.nosync/loop/final-races.log`).

**Wingspan** (`wingspan/`, Nov 30 – Dec 8 2026). Heavy chance and hidden hands. The history ran in three stages:
1. **The engine and all expansions in two days.** Then a 4-player all-sets AlphaZero run (`all4`). It regressed at generation 2 because of pipeline bugs and was deleted.
2. **About 4.5 days of AlphaZero-style runs** (v2a, c2a–c2d, c3a–c3e, c4a). Measured against an external 2-player net (bmboucher's, via `xarena`), they plateaued at −17 to −19 points per game.
3. **A plain PPO self-play baseline** (`ppo1`, no search). It matched the best AlphaZero run's search agent after 1.4 hours of training and reached −1.8 ± 1.2 after about a day. A 4-player PPO run (`ppo4`) then produced the actual deliverable, a bird ranking.

---

## 1. Things that clearly worked (with evidence)

### 1.1 PPO self-play without search, in Wingspan. **Strong.**
- **Evidence.** From the explog (`ppo1-baseline`, `ppo-big-b4-overnight`, `ppo1-anneal`, `ppo1-final-eval`):
  - margin against the external net, by iteration: −49 (i25), −32 (i100), −19 (i275, about 1.4 h, 275k games), −7.2 (i1473);
  - **−1.8 ± 1.2 at i3225** (400 games), confirmed as −2.0 ± 1.0 over 1,000 games, win share 0.45.
- **Comparison.** The best search agent from the AlphaZero line was c4a gen 7 at 200 sims: −18.2. Head-to-head, ppo1 i750's raw policy beat c4a gen 7's raw policy by +15.9 (win 0.92) and c4a gen 7 with 200-sim search by +6.3 (win 0.66) (`ppo1-vs-c4a`).
- **Recipe.** `wingspan/train/ppo.py` + `src/bin/ppo_collect.rs`:
  - 1,000 games per iteration, clip 0.2, 3 epochs, entropy 0.01, GAE λ 0.95;
  - reward = final margin / 100 at the seat's last decision, with normalised advantages;
  - critic = the score head (MSE on final score / 100);
  - 20% of games against a past net (one seat);
  - a 256×6 residual MLP with a **fixed-logit head over factored step ids** (no option-scoring encoder was needed);
  - learning rate annealed linearly 3e-4 → 3e-5 over the last 1,500 iterations.
- **Caveats.**
  - **The anneal's gain is confounded.** The anneal (−6.2 → −1.8) coincided with giving the run the whole machine and 1.5M more games (explog note).
  - **Only one seed of ppo1 was run.**
  - **Search on top of the PPO net adds almost nothing.** Paired results: 32 sims +0.2 ± 0.4, 200 sims +0.8 ± 0.8 at i3225 (`ppo1-final-eval`). So PPO did not create a better prior for search. It replaced search.

### 1.2 Throughput as the decisive variable, in Wingspan. **Strong.**
Measured rates:

| Setup | Rate |
|---|---|
| PPO collection (2p) | about 12 s per 1,000-game iteration (memory note 2026-12-05 18:05) |
| ppo1 end to end, on the whole machine | ≈ 165k games/h (1.5M games, i1714–3214, 11:10–20:20) |
| ppo4 (4p, 512×8 net) | ≈ 40k games/h |
| AlphaZero-style self-play (`TRAINING.md` §5) | 5,500 games/h at 200 sims with the rollout blend (4p); about 6k games/h in practice for the 2p c-runs (1 h per 6,000-game generation) |

- **The gap is 25–50× in games per hour.**
- The research report (`reports/Self play setups for board games.md`) predicted the mechanism: in a noisy game, cheap averaged returns beat sharp-but-few search targets. The c4a diagnostics confirmed it (§2.2).

### 1.3 An external, non-saturating benchmark (`xarena`). **Strong.**
- **What it is.** bmboucher's 2-player core net, bridged into our engine (`wingspan/src/bin/xarena.rs`, `tools/xbridge/`). Its self-play scored 87.6 in our engine against 87.7 in theirs, with a 0.1% fallback rate (memory note `xbridge-external-ai.md`).
- **Why it mattered.** It was the only measure that showed the plateau. Win share against `mcts:200:rollout` read 0.9–1.0 from c2a gen 5, while the net was still about 26 points behind (`wingspan/RETROSPECTIVE.md` §2).
- **Discipline.** The external net was used only as a benchmark and never as training data, at the user's explicit instruction.

### 1.4 The policy head, and data from a strong agent, in Tzolk'in. **Strong.**
- **The policy head was the largest single gain.** With the leaf value held identical (`@1.0`), the policy head alone was worth +9.24 [+7.82, +10.66] over the champion at 2,048 sims (`FINDINGS-net.md` N38a). For scale, the one-ply prior was worth +21.9 over a uniform prior (N43a).
- **Distribution beats quantity.** 400 champion games beat 200,000 warm-start games (N12). A net trained on 7,793 champion games flipped the value-fit ordering against the heuristic within 1,000 steps (N26/N45).
- **Search constants mattered more than budget.** `c_puct` shipped at 2.0 and wanted 0.02 at 8,192 sims. At 2.0 the descent stopped after one turn, so the simulation budget measured flat. Fixing it was worth +10.39 at 8,192 sims (`FINDINGS-mcts.md`, `OVERNIGHT.md`). `pmin=2` was worth another +3 to +5 at no extra CPU.
  - **Lesson.** In a search factored into sub-decisions, `c_puct` and the budget are one knob. A flat "sims don't help" result can be a mis-scaled constant.

### 1.5 The unattended supervisor, launched under launchd. **Strong.**
- **Track record.** `tools/train_forever.py` ran 152 h with 0 failures (`rs/data.nosync/loop/status.json`, commit `6242a94`). It stopped itself on a plateau rule: two consecutive generations not better than their predecessor.
- **Why launchd.** A process started inside the Claude Code harness is reaped when the session ends, and `nohup` does not prevent it (memory `training-campaign.md`).
- **PPO's own resilience.** `ppo.py` saves `state.pt` atomically every iteration. A single Ctrl-C finishes the current iteration, and rerunning the same command resumes. It survived several stops and restarts.

### 1.6 Correctness infrastructure for the engine. **Strong.**
- **Invariant fuzz.** Tzolk'in ran 10,000 games in 23 s and caught bugs on the first game (`rs/docs/RETROSPECTIVE.md` §2). The Wingspan determinized fuzz found the Quail and Petrel leaks (commit `dbea31a`). An all-sets crash rate of 5% was found by a self-play smoke run and fixed before training (`wingspan/TRAINING.md` §5).
- **Rules audits against the rulebook.** They found 30 + 12 issues in Tzolk'in. Two of the "fixes" were wrong, and four times correct ported code was "fixed" into a bug. **Audit findings are hypotheses, not facts.**
- **Pinned binaries per run.** `mcts.rs` changed 830 lines between two pins, so the same spec meant two searches (`rs/docs/STATUS.md`).
- **Brass already follows this pattern.** It has a Copy state, explicit chance nodes, `determinize`, invariants and a fuzzer (`brass/README.md`).

### 1.7 Offline A/B on existing replay. **Strong as a method.**
- **The method.** Retrain on stored games with one change and race the result. It answers net and target questions in about an hour.
- **Examples.**
  - The c2-size sweep: a bigger net alone gave no gain (`c2-size-w256b6`).
  - `value_q 0.5`, i.e. blending the search's root value into the value target: kept, with value CE 0.5688 vs 0.5749 and net-only play 0.61–0.64 vs 0.48–0.51 (`c2-value-q50`).
  - `target-ab-c4a`: +4.0 ± 1.1 for the margin target (see §3.1).
  - The c4a value fit: no training-recipe change moved value R² by more than 0.01 (`value-fit-c4a`).
- **In Tzolk'in.** The `valprobe` offline policy and value probe predicted the arena (`FINDINGS-net.md` N30).

### 1.8 Localising diagnostics on an existing net. **Strong.**
- **Handover by round.** Let a stronger agent play some rounds of our seat. It localised about half of c3b's gap to round 1 (`r1-ablation-c3b9`). The teacher-free version, the same net at 10× sims, showed the same shape at a quarter of the size (`diag-handover-c3b9-selfstrong`).
- **Per-move regret did not localise the gap** (flat at 0.005 per move), but handover did.
- **Rut origin and style profile.** The bootstrap agent's habits persisted through training (`c3a-rut-origin`).
- **Final PPO gap analysis.** Rounds 1–2 were level, and the remaining gap was spread over rounds 3–4 (`ppo1-final-eval`).

### 1.9 Attribution discipline. **Process; the user valued it highly.**
- **The practice.** Every change behind a default-off flag, every result in `tools/explog.py` with hypothesis, metric, CI, decision, commit and binary hash (memory `wingspan-training-improvement.md`).
- **The payoff.** The log made this report's verification possible.

### 1.10 Replay compression. **Strong.**
- `.wsz` (zstd) cut 7.0 GB to 0.16 GB per 2 generations (44×), with identical rows (`replay-wsz`).

---

## 2. Things that clearly failed or wasted time (with evidence)

### 2.1 Starting with the hardest configuration. **Strong.**
- **What happened.** Wingspan trained 4 players with all expansions first: `all4`, deleted Dec 1, then v2a. There was no external yardstick for that configuration.
- **The evidence.** The later 2-player core net c2c gen 14 beat v2a gen 16 in 4-player core games: 0.645 vs 0.445 against rollout (`wingspan/RUNS.md`, v2-core-c2c row).
- **The cost.** Most of the expansion work done on Dec 1 (Asia, Americas, promos) was never used in training. The user's eventual goal was 4-player **core** only (memory `training-campaign.md`).

### 2.2 AlphaZero visit-count targets in a noisy game, at about 200 sims. **Strong.**
The c4a diagnostics (`c4a-diagnostics`, `explore-check-c4a4`):
- **The search target taught nothing.** The visit target was barely sharper than the prior: KL 0.004–0.008, top share 0.43 vs 0.39. Priors were nearly uniform (normalised entropy 0.99).
- **Search Q values could not separate moves.** The top-2 Q gap was 0.6–0.9 points against its own noise of 0.3–0.8 (ratio 0.8–1.4). Q values sat within about 0.01 of each other.
- **Outcome noise is large early.** One finish's SD was 8.0 / 6.3 / 4.0 / 1.9 points by round, and the position explains only 37% of result variance in round 1.
- **The outcome.** About 4.5 days and 29+ generations of c2/c3 runs. They reached about −19 by c2b gen 7, then stayed flat for 22 generations (`wingspan/RETROSPECTIVE.md`).
- **What it does not show.** Gumbel completed-Q at 16–32 sims (report P1) was **never run as a training regime**. Gumbel was only tested as a play-time search option in N4 (`N4-search-gumbel16-tuned`: worse at 200 sims, measured against the saturating rollout anchor). So "Gumbel AlphaZero fails here" is untested, not refuted.

### 2.3 Tuning from the bottom of the stack while the metric was saturated. **Strong.**
- **What was tuned.** About 100 pre-run experiments (Tier 0/1/2, night N1–N5) on LR, weight decay, batch, steps, dropout, net size, c, FPU, Gumbel and q-normalisation. All were scored by win share against `mcts:200:rollout`.
- **What it found.** Nearly all were within noise. Only playout mix 0.5 (mix 0 cost −17 centred points) and 400 sims over 200 (+6.5 centred) were large (explog `N4-search-sims400`, `RETROSPECTIVE.md` §1).
- **Bigger nets did not help either.**
  - In PPO: ppo-big (512×8) was level with ppo1 at equal games and 1.5× slower per iteration.
  - Tzolk'in: MAIN (4.3M parameters) vs SMALL (1.9M) gave 0.0001 RMSE on honestly held-out data (`FINDINGS-net.md` N53, N60).

### 2.4 Diagnosing by guess, then launching runs. **Strong.**
- **The pattern.** The tuck gap was blamed on the greedy3 playout, and c3a was launched on that guess. The rut-origin test then took under an hour and showed the habits were already in the random-rollout bootstrap (`c3a-rut-origin`).
- **Exploration variants.** c3b–c3e (temperature all game, ε-explore + 800 sims, uniform bootstrap, learned plans) all converged to −19 to −25. Up to four ran at once and shared the machine.
- **The cost.** About 40 wall-clock hours after the ceiling was reached on Dec 3 did not move it (`RETROSPECTIVE.md` §1).

### 2.5 Pipeline bugs found only after training started. **Strong; repeated across both games.**

Wingspan `all4` (IMPROVEMENT-PLAN TL;DR, memory note):
- **Card-dropout scale mismatch.** The card embedding sum was not rescaled, so inference saw about 2× the training signal.
- **Training window shorter than one generation.** 700k records ≈ 2,200 games < 3,000 games per generation, so the bootstrap data got pruned.
- **Gate drift.** The gate threshold equalled the null, so an equal net passed about half the time. Training also warm-started from rejected nets.
- **Wrong SPRT thresholds.** c2a ran 4-player SPRT thresholds through gen 5 of a 2-player run (memory `xbridge-external-ai.md`).

Tzolk'in:
- **Scrambled policy targets** (`FINDINGS-net.md` N28). Visit counts were scattered at edge index instead of head slot, wrong on 32–100% of nodes for three heads. The loss still decreased.
- **The `Take` pointer head never had a gradient**, so it was worse than uniform (N28/N31).
- **Held-out probes were not held out** (N53). `VALPROBE_FROM` pointed at a training shard, which produced a false "capacity binds" conclusion that steered decisions (N45(d) was later retracted in N60).
- **Contaminated arena numbers.** An `arena --resume` summariser appended random-vs-random junk blocks to live result files, contaminating every arena number before 00:53 on one night (`FINDINGS-mcts.md` RETRACTION).
- **A pinned binary was invalidated by a rules commit** (`9bfcb6e`) **while `RULES_VERSION` stayed 1** (N23). The version stamp existed but nobody bumped it.
- **`pkill -f` killed other workstreams' processes**, twice (N14, N33a).

### 2.6 Planning estimates that were far off. **Moderate.**
- **Tzolk'in throughput.**
  - `LEARNING.md` §7 planned 3,000–6,000 games/h. `COMPUTE.md` revised that to 19,000–25,000 games/h on the Mac.
  - Actual ladder self-play ran at **0.14–0.15 games/s, about 540 games/h** (`rs/data.nosync/loop/genm0002.log`: 16,000 games in 112,331 s). The setting was 2,048 sims with the heuristic blend at 0.5.
  - Even allowing for 2,048 rather than 800 sims, that is an order of magnitude below plan.
  - A MAIN generation took about 31 h of self-play plus about 7 h of races. Only 8 ladder generations (about 100k games) ran in total.
- **Tzolk'in hardware.** `LEARNING.md`'s "CPU-bound, does not GPU-accelerate" was itself reversed by `COMPUTE.md`, because batching was worth 20.3×.
- **Lesson.** Measure end-to-end games/h on the real pipeline before planning generations. Instrument batch-size histograms.

### 2.7 iCloud data loss and the deletion of replay. **Strong.**
- **iCloud.** A 15 h Tzolk'in generation (gen0022) was silently lost: iCloud evicted the growing `.part` file and writes went to an orphaned inode (memory `data-not-under-icloud.md`).
  - Fixed with `data → data.nosync` symlinks and by making a failed `roll` fatal.
  - The repo is still in `~/Documents`. Brass needs the same `data.nosync` from day 1.
- **Deleted replay.**
  - About 36 GB of Wingspan replay and checkpoints (c2a–c3e) was deleted at the user's request on Dec 5.
  - v2a / v2-core-c2c replay was pruned Dec 4.
  - The Tzolk'in ladder trained each generation on the previous generation's replay only.
  - None of these runs can resume their training windows or support later offline A/B.
  - Disk was not the constraint: about 200 GB was free.

### 2.8 Agent and session fragility. **Strong.**
- "Eleven agent runs here have been killed mid-flight by usage limits" (`rs/docs/STATUS.md`). Reports carrying interface seams were lost (`AGENTS-IN-FLIGHT.md`).
- **Fix adopted:** findings logs written as results land, and a single status page.

### 2.9 Over-building side infrastructure during training. **Moderate.**
- **What was built.** A phone dashboard refreshed hourly by a scheduled task, which also restarted dead runs; the GUI; bird ratings per card set.
- **The user's reaction.**
  - Stopped dashboard updates Dec 5.
  - Repeatedly asked that nothing be deleted ("Stop deleting files"; each `delete_asset` call prompted them).
- **The cost** is not measured, but the dashboard refresh and its permission prompts were friction (memory `no-asset-deletes.md`).

---

## 3. Contested or unclear

### 3.1 "The value target (win/score blend) was the root cause" — **overstated in `TRAINING_LESSONS.md`**
- **The claim.** `TRAINING_LESSONS.md` says the problem was found "at level 1 with a one-line change", and attributes the 19-point gap to the outside net to its margin target.
- **The evidence is mixed.**
  - **For it.**
    - Offline `target-ab-c4a`: same games, margin-target net vs blend net, **+4.0 ± 1.1 points**, win 0.559 ± 0.045. Caveat: the games came from the margin-target run.
    - The value check found the score head predicting the stronger player's score 24–37 points too low (`value-check-c3b9`).
  - **Against it as *the* cause.**
    - c4a (margin target `sigmoid(margin/25)`, from scratch) reached **−18.2** at gen 7, no better than c3a's −17.6 on the blended target (memory: "Margin target alone did not beat c3a").
    - The research report says the same: the bottleneck was the flat visit-count target, not the value scale (§2.2).
    - The outside net differs in algorithm (PPO), throughput (7.4×) and encoder (option scoring), so the 19-point comparison is confounded.
  - **Not tested.** A linear (unsquashed) margin target in AlphaZero. c4a still used `sigmoid(margin/25)`, as `RETROSPECTIVE.md` §6 itself notes.
- **Verdict.**
  - A margin-based objective is a sound default, and PPO with a linear margin reward worked. Keep the rule "one quantity, no win+score blend".
  - But the blend explains perhaps 4 of the 19 points. The bigger lever was the training regime: search targets vs PPO at high throughput.
- **On the "inherited from Tzolk'in" claim in `RETROSPECTIVE.md`.**
  - Tzolk'in's target was actually `tanh((score − mean)/25)`, a centred, nearly linear margin, chosen with an explicit argument against win targets (`rs/docs/LEARNING.md` §3.2).
  - The Wingspan blend (β 0.3, T 8) was a new choice (`wingspan/TRAINING.md` §2). The good lesson already existed in the repo and was lost in the port.

### 3.2 Does search help? It depends on the game and on the policy's strength.
- **Tzolk'in (low chance, tactical).**
  - Search was worth a lot: 32,768 sims > 8,192 by +2.45; the c_puct fix gave +10.
  - The AlphaZero-style ladder did improve: p2000 → genm0004 +9.8 over about 8 generations.
- **Wingspan.**
  - **For a weak policy, search helps.** On c4a gen 4, the sims sweep against the external net read: policy −29.1, 8 sims −30.1, 32 sims −24.0, 200 sims −18.2, 800 sims −16.1.
  - **For a strong PPO policy, search adds about +0.8.**
- **Unclear for Brass.** Brass is closer to Tzolk'in than to Wingspan in luck (hidden hands, but a deterministic board), so the search slope must be measured, not assumed.

### 3.3 Did the Tzolk'in ladder plateau because of the game or the recipe? Unclear.
**What the ladder did.**
- Gains by generation: +2.71 → +0.95 → +0.48 → −0.21 (SMALL), then +2.13 → +0.74 → −0.21 → −0.22 (MAIN).
- Each generation trained only on the previous generation's replay (8–16k games; `train.py --replay replay-genXXXX` in `gen-0023.log` and `genm0004.log`).
- The leaf stayed blended 50/50 with the hand-written heuristic (`@0.5`). The net alone loses (N19/N20).
- `value_mix`, the root-value target that N58 and N60 identified as the fix for a saturated value head, was built but **not used** in the ladder.

**Why the plateau is ambiguous.**
- The "converged" verdict may be an artefact of the one-generation window plus a saturated value head, rather than a ceiling of the game.
- Nothing rules out non-transitivity: the anchor kept rising slightly (+9.24 → +9.92 → +9.80).

### 3.4 4-player handling
- **Wingspan.**
  - ppo4 used margin = own score − mean of others for the PPO reward, and a softmax-over-seats share for the value head.
  - It reached +34 vs 3 seats of c2c gen 25. That anchor is weak, so the figure says little about absolute strength.
  - The 4-player bird values correlated with the 2-player references at Spearman 0.63–0.68 (`final-4p-results`).
  - There was no external 4-player benchmark.
- **Tzolk'in** used a max^n backup with a per-seat value vector and rotation blocks with a 25% null. This worked mechanically.
- **Not measured in either project:**
  - whether "minus mean of others" beats "minus best opponent";
  - whether 4-player self-play cycles.
- **Transfer is mildly positive.** The 2-player core net transferred better to 4-player core than a net trained on 4-player all-sets data (§2.1). That is one data point.

### 3.5 Entropy, batch size per iteration, LR anneal (PPO)
- **Entropy.** Sweeping 0.03 and 0.05 gave no gain over 0.01. This contradicts the literature's 0.05–0.2 recommendation (one seed each, ~700 iterations).
- **Iteration size.** 4,000 games per iteration was slightly worse per game than 1,000.
- **LR anneal.** It helped, but is confounded (§1.1).
- **Grade.** Moderate. These are single-seed runs on one game.

### 3.6 The heuristic as prior and leaf
- **Tzolk'in.** The heuristic was both the leaf value and the MCTS prior (`OVERNIGHT.md` "Coupling worth knowing"). Every evaluator change moved two axes at once, and measurements went stale three times (+13.32 → +7.45 → +9.21 for the same spec).
- **The heuristic was valuable.** It was the teacher for p2000 and stayed in the final agent.
- **It was also very costly.** `FINDINGS-eval.md` runs to 4,836 lines of evaluator tuning.
- **Wingspan's PPO line needed no heuristic.**

---

## 4. Concrete implications for Brass

Brass at a glance (from `brass/README.md`, `RULES.md`, memory `brass-engine.md`):
- 2–4 players; the most VP wins.
- Two eras, heavy player interaction (shared network and markets).
- Hidden hands and face-down discards; chance in the card draws and merchant tiles.
- The engine is factored into small decisions on a frame stack, with a Copy state, `determinize`, invariants and a fuzzer.
- One ruling is still open: the coal distance for a rail link.

### 4.1 Before any training (about a day; each step prevents a past failure)

**1. Settle the open rail-link coal ruling and freeze the rules.**
- Add a `RULES_VERSION` and `ENCODER_VERSION` stamped into every record, plus a test that fails if engine files change without a version bump. Tzolk'in had the stamp but never bumped it (N23).

**2. Make storage safe and launch long runs properly.**
- Create `brass/data.nosync` and symlink `data` to it.
- Make any failed write fatal.
- Launch long runs under launchd (or the user's terminal), not from a Claude session.
- Every long process must checkpoint atomically and resume with the same command (as `ppo.py` does).

**3. Decide the end goal with the user first: 4-player strength or analysis.**
- In Wingspan the goal turned out to be a 4-player core bird ranking, and 2-player strength was irrelevant.
- If the goal is 4-player, still debug on 2 players, but plan the 4-player run early.

**4. Run the cheap measurements on the real pipeline.**
- **End-to-end games/h** for random play and for policy-only play.
- **Noise floor.** Reseeded finishes from mid-game states; outcome SD by era.
- **Target audit.** A histogram of final margins.
- **An absolute sanity number** for good human scores, taken from a source.

**5. Write and test the encoder with a hidden-information swap test.**
- Swapping opponents' hands and the deck must not change the observation (Wingspan `tests/encode.rs`).
- Check the factored-step → head-slot mapping explicitly. This was the Tzolk'in N28 bug, and it was invisible in the loss.

### 4.2 Algorithm: start with PPO, measure search, don't start with AlphaZero ladders

**1. Start with PPO.**
- **Recipe:** port `wingspan/train/ppo.py` + `ppo_collect` nearly verbatim:
  - linear margin reward (2p: difference; 3–4p: own − mean of others, or test own − best other), with advantage normalisation;
  - GAE λ 0.95, clip 0.2, 3 epochs, entropy 0.01 (sweep only if collapse appears);
  - about 1,000 games per iteration;
  - 20% of games against a past net;
  - LR anneal once the curve flattens.
- **Why:** it reached near-parity with a strong external net on one machine in about a day, and it needs no heuristic.

**2. Measure the search slope on the PPO net** (policy vs 32, 200 and 800 sims, paired seeds).
- **If it is steep**, as Tzolk'in's was (Brass is more deterministic and tactical than Wingspan), add search:
  - at play time first;
  - then as a training improvement via a Gumbel/completed-Q target at low sims, or ExIt-style distillation.
- **If it is flat**, stay with PPO.

**3. If you do use MCTS training targets:**
- log the KL(target‖prior) and the Q-gap / Q-SE ratio from the first generation (`wingspan/src/bin/diag.rs`);
- scale `c_puct` with the budget for factored trees (Tzolk'in: 0.06 at 2,048 sims, 0.02 at 8,192);
- do not gate on a weak anchor.

### 4.3 Value and auxiliary heads
- **One value quantity, unsquashed or nearly linear.**
  - 2 players: margin / constant.
  - 3–4 players: a per-seat vector of score minus the mean (or the best) of the others.
- **Never blend win and score.**
- **Auxiliary heads are cheap.** Per-seat final score, era-1 vs era-2 VP, link vs building VP, income.
  - Tzolk'in built a `decomp` head but **never supervised it** (memory `training-campaign.md`). Wire its targets, or don't build it.
- **Calibration check every few iterations.** Predicted vs realised margin on off-policy games: heuristic bots, a high-sim search, and older checkpoints.

### 4.4 Evaluation

**1. A non-saturating primary metric:** mean margin with a 95% CI over paired, seat-rotated deals. Win share against a weak bot saturates within a few generations.

**2. An external opponent, if one exists.**
- Check for public Brass AIs or bots (the official app's AI is not scriptable).
- If there are none, use a teacher-free panel:
  - frozen checkpoints (i100, i500, …);
  - a heuristic bot;
  - the current net at 10× sims;
  - cross-play between independent runs.

**3. Run the evaluation in the background on pinned binaries, one writer per file.**
- Never summarise by re-running an arena with resume on a live file (the Tzolk'in contamination).
- Hold out by whole games, and check the holdout really is unseen (Tzolk'in N53).

**4. Build the handover-by-era/round measurement before the first long run.** It was the most informative diagnostic in Wingspan.

### 4.5 Compute (M4 Pro, 14 cores, 24 GB, MPS)

**Where the time went.**
- **Wingspan PPO:** Rust collection with batched CPU inference (Accelerate BLAS), plus PyTorch on MPS for updates. That gave about 165k games/h (2p, 256×6) and about 40k games/h (4p, 512×8).
- **Tzolk'in AlphaZero:** search, at about 540 games/h.
- **Neither project measured which side, collection or update, bound PPO.** Measure it in iteration 1.

**Practice.**
- **One main run gets the whole machine.** Concurrent runs (c3a–c3e four at once; ppo-big and ppo-b4 beside ppo1) slowed the main line and confounded comparisons by games.
- **Start the net at about 256×6.** Bigger nets showed no gain at equal games in either project.

### 4.6 Process (what the user valued, and what wasted time)

**Do:**
- Ask before big decisions: ruling ambiguities, end goal, player count, starting a run, deleting data.
- Keep every change attributable: flags default-off, the experiment log with commit and binary hash.
- Give a simple progress command (bar + margin vs anchors).
- Write findings to disk as they land, because agent sessions die.

**Don't:**
- Build dashboards or schedule refreshes unless asked.
- Delete replay. Keep it compressed (`.wsz`-style), so offline A/B and resume stay possible.
- Train on outside agents' games. The user wants pure self-play.

**The stopping rule.**
- When the non-saturating metric is flat for 3 evaluations, stop generating.
- Run the `TRAINING_LESSONS.md` plateau checklist on the existing net:
  - search amplification;
  - off-policy calibration;
  - handover by round;
  - offline A/B.
- Only then start a new run that changes one named thing.
