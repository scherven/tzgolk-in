# Catching local maxima: opponents, exploiters, measurement (design, 2026-12-09)

Self-play with one shared net settles into one style. Nothing in training measures how far the opponents could exploit that style, or whether other styles would do better. This document surveys what the framework would need to catch that, using Brass as the test case. No forced moves: the policy being trained always chooses its own moves.

## Evidence from existing runs

Every training game is kept (`RUN/games/iNNNNN.bin.zst`), so `brass/ai/src/bin/habits.rs` can replay any run's history. It replays 300 games per checkpoint, every 10th iteration, in about 20 s per run. Curves are in `brass/data.nosync/habits/`.

- **Openings are inherited, not discovered.**
  - pilot-b (2p): round-1 scouting went from 0% to 100% between iterations 500 and 1,400.
  - In that same window cotton fell from 1.8 to 0.04 per player-game.
  - 4p-b started from pilot-b and scouted 100% at iteration 0. It drifted to about 55% (sampled moves).
  - 4p-a, trained from scratch at 4 players, never scouts in round 1.
  - So one switch of style happened during self-play, and later runs inherited its result instead of rediscovering it.
- **Chains never completed are never learned.**
  - Pottery II is developed 0.05–0.2 times per player-game in every run.
  - Pottery III was built 0.00–0.01 times per player-game at every checkpoint of every run. The payoff of that chain has essentially never been in the training data.
- **Things that were tried and dropped.**
  - Cotton: 4p-a about 1.0 → 0.16; pilot-b 1.8 → 0.04.
  - With a field of copies, nobody can tell whether it was dropped for good reason.
- **Cross-play (net's top choices, 200 deals with seats rotated).**
  - 1 × 4p-a vs 3 × 4p-b: −10.0 ± 0.8 VP.
  - 1 × 4p-b vs 3 × 4p-a: +1.7 ± 0.9 VP.
  - 4p-b is stronger, but its edge is much smaller in a field that opens fast. The nets differ in more than the opening, so this does not isolate it (see M3).

### Tests with existing nets (2026-12-09 evening)

All were run with the nets' top choices, 1,000 deals with seats rotated, and the iteration-780 nets of 4p-a and 4p-b. The tools now exist: `arena --a-until PHASE --a-then SPEC` (one seat hands over at a game phase), and agent specs `net:PATH#GROUP=MULT` (an action group's odds scaled).

- **pilot-b's switch (2p) was real progress.** A round-robin of iterations 300–2,600 is fully transitive. Every later net beats every earlier one; for example, iteration 1,400 (after the switch) beats 800 (cotton era) by 12 VP.
- **Opening swap: each mid-game needs its own opening.**
  - 4p-a's canal rounds 1–2, then 4p-b, costs 4p-b 4–6 VP in either field: in a field of 3 × 4p-a, +2.0 → −2.2; in a field of 3 × 4p-b, 0 → −5.7.
  - 4p-b's opening, then 4p-a, costs 4p-a 7–12 VP.
  - The opening can't be separated from the follow-up each net learned, so this does not show the fast opening is worse in itself.
- **Biased copies (D4) barely change play.** The argmax policy is confident enough that ×8 or ×0.2 on most groups moves habits only a little (Pottery ×8: Pottery I 0.72 → 0.82; Pottery III still 0). Margins move by 0.1–0.6 VP.
  - Only "no scout" is a real style. Alone it loses 4.5 VP; 4p-b alone among three of them gains 5.6.
  - Biases are a weak diversity source unless much larger, which amounts to forcing. D4 is demoted.
- **Field asymmetry.** 4p-b exploits a field of its own style minus scouting well (+5.6, while that style alone loses 4.5). Against a field of 4p-a it gains only +2.0, though 4p-a alone among 4p-b loses 11.1. Either 4p-a's field holds itself together well, or 4p-b does not adapt to opponents unlike itself. This needs the exploiter and diverse-pool tests.

### Built (2026-12-09, smoke-tested only; no real runs yet)

- **E1 exploiter runs:** `ppo.py --opp SPEC [--opp-seats N --opp-prob P]` (opponent seats are never trained on) and `--shape STATE.pt [--shape-coef 1]` (potential-based shaping from a frozen critic's margin estimate).
  - A ready campaign: `brass/ai/campaigns/exploit.json` (x-4p-b-i780, an exploiter against frozen 4p-b iteration 780; its eval is the deviation gain).
  - The lifecycle (freeze, reset, pool) is still manual.
- **D1 untrained windows:** `--explore-prob F [--explore-len 12 --explore-temp inf --explore-mid M]`.
- **D2 restarts:** the brass `starts` tool builds an archive of (deal, action prefix) positions per cell from kept games, and `ppo.py --starts FILE --start-prob P` starts that share of games there.
  - Cells: pottery_I_built, pottery_II_gone, cotton_2, manu_III, few_loans_rail, and opening_RUN (another run's canal rounds 1–2).
  - The first archive is `brass/data.nosync/starts/4p-b-a.jsonl`, from 79,000 games of 4p-b and 4p-a, iterations 840–880.
- **Logs:** a game's tag records how many leading decisions weren't the trained policy's (prefix or explore window), and `habits` skips them.
- **E2 league:** `ppo.py --league FILE [--league-prob 0.2]` (train/league.py).
  - The league file lists opponents: fixed nets, `latest:RUN` (another run's newest kept net), frozen exploiters, and the run's own past nets (`"own_past": true`).
  - Each iteration one opponent is picked by PFSP over the main net's measured win share against it (EMA in RUN/league_stats.json). Opponents it already beats fade out.
- **E1 lifecycle:** `--freeze-gain VP` / `--freeze-after N` with `--freeze-to LEAGUE.json` and `--reset-from STATE.pt`. A frozen exploiter joins the league; the exploiter then restarts. Events go to RUN/lifecycle.jsonl.
- **M4 curve:** `tools/exploitability.py campaign --target RUN --at 300,600,900 ...` writes a campaign of exploiters, one per checkpoint, and `report` prints and plots their gains.
  - `--init` now accepts a play-time net file; the critic starts fresh, so use `--warmup`.
- **D3 style slots:** `ppo.py --style-set FILE [--style-prob 0.3]`. The net gets a style embedding added to the stem (zero-initialised, so slot k starts as the net it came from).
  - Slot k is rewarded margin + λ_k × (weighted aux targets), with the aux head's predictions as that part's baseline.
  - λ_k shrinks ×0.8 per iteration while the slot's margin is below the floor, and recovers ×1.05 up to its start.
  - Agents play a slot with `net:PATH~K`; slot 0 is the main net. Brass styles: `brass/ai/campaigns/styles.json` (Pottery, cotton, links, income).
  - Rust and PyTorch agree with styles on (parity 2e-5).

### Results (2026-12-10/11)

- **Lead target (4p-lead, branched from 4p-b i780):** no gain.
  - Alone against 3 × 4p-b it stayed at −1.4 to −2.0 VP (about 21% wins) from k = 200 to 1600.
  - Its habits match 4p-b's within noise.
- **Exploiters find no holes in 4p-b.** Each is PPO from the target, against 3 × the frozen target, with i2392-critic shaping.
  - Final gains: i300 +5.9, i600 +3.4, i900 +2.1, i2392 +0.05.
  - 4p-b's own training gained +6.0, +2.5 and +1.8 VP over the same 460 iterations.
  - So exploiting adds at most about 0.9 VP over plain improvement, which is noise to small.
- **Style slots (λ 0.3–0.5, 30% of games, 75 seats per style per iteration):** small tilts toward each target at under 0.6 VP cost.
  - Pottery VP +1.5, link VP +2.0, income +0.7.
  - Cotton is unmoved: nothing builds it, so there is no reward signal.
  - No slot builds Pottery III.
- **Test-time search pays in 4p.** Gumbel root search over 4p-b i2603, 300 deals:

  | Agent | vs 3 × 4p-a i2720 | vs 3 × itself |
  |---|---|---|
  | raw net | −0.59 ± 0.70 | 0 |
  | sims 16, k 4, 10 turns | +3.64 ± 0.66 | +5.43 |
  | sims 16, k 4, 4 turns | +3.03 ± 0.68 | +4.69 |
  | sims 32, k 8, 10 turns | +3.70 ± 0.65 | +6.40 |

  - That is about +4.2 VP against an opponent search can't predict. The policy is well short of its own one-step improvement; this is the clearest headroom found so far.
- **2p search distillation (search1) failed** toward the improved policy. Entropy rose 0.47 → 1.54, and the net fell to −8.8 VP vs its start in 24 iterations.
  - The move search plays is a Gumbel sample of that same policy, so it would flatten the net too.
  - `--search-target argmax` (one-hot at the improved policy's argmax) is the fix being tried.

### Running 2026-12-11 (all from 4p-b i2603; until about 08:30)

- **4p-league:** league file `brass/ai/campaigns/league-4p.json`, league-prob 0.4, explore-prob 0.05.
  - The pool is 4p-a, 4p-lead, 4p-b i1600, 4p-b with no scout, 4p-b with Pottery ×50, the i2392 exploiter, the four style slots, and its own past nets.
- **4p-cont:** plain continuation, the control for the league run.
- **4p-search80:** search distillation with argmax targets.
  - Settings: sims 16, k 4, 10 turns, turn-level decisions only, 80 games per iteration, window 5, lr 1e-4.
- **4p-styles:** continues until about 07:20.
- **brass-bench-after:** when these stop, it plays each newest net 1 vs 3 against 4p-b i2603 (both ways) and 1 vs 3 against 4p-a. Output: `brass/data.nosync/bench/after.jsonl`.

### Results of the 2026-12-11 runs (500 deals, margin in VP, ± 95%)

| Run (iterations) | vs 3 × i2603 | i2603 vs 3 × run | vs 3 × 4p-a |
|---|---|---|---|
| 4p-league (1140) | +0.78 ± 0.42 | −1.73 | +1.44 ± 0.53 |
| 4p-cont (1110) | +1.28 ± 0.42 | −1.57 | +0.30 ± 0.56 |
| 4p-styles (3375) | +1.70 ± 0.45 | −4.69 | +3.50 ± 0.53 |
| 4p-search80 (130) | −10.31 ± 0.52 | +8.82 | −7.58 ± 0.57 |

- League vs control: no clear difference. Their eval curves vs i2603 track each other (about +1 by iteration 1100).
- 4p-styles is the best net, but it ran three times as long; at iteration 1000 it was at +1.2 vs i2603, the same as the control. 4p-b is still improving slowly (about +1–2 VP per 1000 iterations).
- Search distillation collapsed even with argmax targets: −4.7 by iteration 16, −10 by 50, flat after.
  - Turn-level entropy 0.42 → 1.12, sub-decision entropy 0.59 → 0.88.
  - Cross-entropy to the search's choice started at 0.74 with net entropy 0.42: the search disagrees with the net often, and its choice is noisy (16 sims of a stochastic 10-turn rollout). Fitting a noisy argmax learns the spread of argmaxes, so the net flattens.
  - Search mode also drops the PPO loss, so unsearched sub-decisions get no policy signal at all and drift through the shared trunk.

### Running 2026-12-11 09:37–19:37: search as an auxiliary target (`brass/ai/campaigns/saux4p.json`)

- Games are sampled from the net (search option `play=net`), so PPO stays on-policy on every decision; 5% of turn decisions are also searched (16 sims, k 4, 10 turns) for a target.
- Update: PPO + coef × cross-entropy to the search's best move, on searched rows whose improved policy puts ≥ 0.9 on one move (about 68% of them).
- 4p-saux uses coef 0.5, 4p-saux-hi coef 2.0. Both start from i2603 with 4p-cont's settings, so 4p-cont's eval curve is the control. About 75–120 s per iteration (4p-cont: 26).
- Result (iteration ~280, vs i2603, 200 deals): **4p-saux −10.9, 4p-saux-hi −18.0**, control +0.2 to +1.2. Both fell within 25–75 iterations, then stayed flat, and entropy stayed flat (0.43–0.47).
  - The damage grows with the weight, while entropy stays steady.

### Why distillation fails (2026-12-11 evening)

- **The target is good.** `brass/tools/search_pick.py`, 300 deals, i2603 choosing turn moves by:

  | Pick | vs 3 × 4p-a | vs 3 × itself |
  |---|---|---|
  | raw net | −0.49 ± 0.73 | 0 |
  | the search's own pick | +2.95 ± 0.70 | +5.52 ± 0.53 |
  | improved policy's argmax (`pick=target`, the training target) | +3.39 ± 0.64 | +6.30 ± 0.51 |
  | the same, simulated moves only (`pick=visited`) | +3.55 ± 0.65 | +6.43 ± 0.51 |

  The target equals the played move 89% of the time (98.7% on the confident rows).
- **A gentle update does no harm, but learns almost nothing.** `brass/tools/distill_probe.py`: 400 games, 34k confident targets, KL to the original policy on all other rows, lr 1e-4, 3 epochs.
  - Held-out agreement with the search: 85.8% before, 86.0% after. vs 3 × 4p-a: −0.43 ± 0.73 (start −0.49).
  - Control with the net's own sampled moves as targets: 85.8%, −0.82 ± 0.69.
- Likely cause of the saux collapse, not tested directly: the search loss is averaged over its own rows, about 2% of each minibatch, so each one weighs 25–100× a PPO row, at lr 3e-4. With little learnable signal that is mostly noise.
- **At 16 simulations the search's departures from the net are mostly not repeatable.** `brass/tools/search_repeat.py`: 80 games, 9,920 identical positions, k 4, 10 turns, different search seeds.

  | Simulations | departs from the net's top move | a second search departs to the same move | same, confident (≥ 0.9) departures | s per 80 games |
  |---|---|---|---|---|
  | 16 | 24% | 34% | 42% | 49 |
  | 64 | 21% | 48% | 64% | 164 |
  | 256 | 27% | 57% | 72% | 647 |

  - A 256-simulation search agrees with 54% of the confident departures at 16 simulations, and 76% of those at 64.
  - So there is a real signal, but the 16-sim targets we trained on were about half noise exactly where they had something to teach. 64 is the better trade.
  - Even 256 doesn't reach 100%: the 4 candidates are themselves drawn at random (Gumbel), so a good move is sometimes never tried.
- **With cleaner targets a gentle update gives a small real gain.** `brass/tools/distill_probe.py`: 2,000 games at 64 simulations (67 min), KL to the start net on unsearched and unconfident rows, 3 epochs, 200 games held out (2,107 confident departures). Arena: 4,000 deals.

  | Net | training games, lr | plays the search's departure (held out) | leaves a move the search agreed with | vs 3 × 4p-a | vs 3 × i2603 |
  |---|---|---|---|---|---|
  | i2603 (start) | – | 0% | 0% | −0.47 ± 0.20 | 0 |
  | s400 | 400, 1e-4 | 5.9% | 0.7% | −0.38 ± 0.19 | +0.23 ± 0.11 |
  | s1800 | 1800, 1e-4 | 7.6% | 0.8% | −0.32 ± 0.20 | +0.25 ± 0.11 |
  | s1800-fast | 1800, 3e-4 | 9.4% | 1.2% | −0.36 ± 0.20 | +0.25 ± 0.12 |
  | self1800 (control) | 1800, 1e-4 | 4.3% | 0.7% | −0.54 ± 0.20 | −0.04 ± 0.10 |

  - The net learns few of the departures, and 4.5 times the games adds no measurable strength. The gain against 4p-a is within noise.
  - One round on 400 games costs about 14 min of search. Plain PPO (4p-cont) gained +1.3 in 8 hours, about +0.04 in that time. Whether repeated rounds add up is untested.

### Result 2026-12-12 00:53–09:11: repeated rounds made the net worse (`selfplay/train/expert.py`, run 4p-expert)

- Each round: 400 games with every turn decision searched at 64 simulations, then one gentle update (as s400, plus the value heads), then repeat from the new net. 2,000 deals vs 3 × i2603 and vs 3 × 4p-a after each.
- Bar: 4p-cont after the same 8 hours, +1.48 ± 0.15 vs 3 × i2603 and +0.48 ± 0.20 vs 3 × 4p-a (4,000 deals; i2603 itself is −0.47 vs 4p-a).
- **It failed.** 16 rounds, 1 seat, 2,000 deals each:

  | Round | vs 3 × i2603 | vs 3 × 4p-a | departs | entropy |
  |---|---|---|---|---|
  | 0 | 0 | −0.52 ± 0.27 | – | – |
  | 1 | +0.08 ± 0.15 | −0.48 ± 0.28 | 12.1% | 0.505 |
  | 5 | +0.05 ± 0.19 | −0.72 ± 0.28 | 12.3% | 0.513 |
  | 6 | −0.28 ± 0.20 | −2.00 ± 0.29 | 12.3% | 0.519 |
  | 8 | −1.85 ± 0.23 | −3.75 ± 0.31 | 13.4% | 0.529 |
  | 12 | −2.51 ± 0.23 | −1.85 ± 0.29 | 14.3% | 0.546 |
  | 16 | −2.70 ± 0.23 | −1.47 ± 0.28 | 15.1% | 0.562 |

  (`departs` and entropy are measured on that round's games, before its update.)
- The first rounds gained nothing measurable, then it fell from round 6 and never recovered against i2603. The search disagreed with the net more each round, not less, so the net was not absorbing it.
- The cause is not tested. One candidate: the KL anchor is to the previous round's net, so small errors can add up, and no term rewards the actual game result. The one-round tests could not show this.
- Speed: about 33 min per round (22–34), against 15 planned, so 16 rounds instead of about 30. More rounds would not have rescued this trend. The cause of the slowness is not known; a memory-hungry script running at the same time was one suspect.
- Decision rule set beforehand: it fell short, so drop search training and keep the search for play time only.

### Search at play time on 4p-styles (2026-12-12)

`brass/tools/search_pick.py --net 4p-styles`, i03375, `k=4,turns=10,pick=visited`, 1 seat, 300 deals:

| 4p-styles plays with | vs 3 × 4p-a | vs 3 × i2603 | vs 3 × 4p-styles | s per decision (one core) |
|---|---|---|---|---|
| raw net | +3.95 ± 0.68 | +2.07 ± 0.54 | 0 | – |
| 16 simulations | +7.80 ± 0.64 | +6.52 ± 0.52 | +5.68 ± 0.51 (win 43%) | ~0.06 |
| 64 simulations | +9.94 ± 0.63 | not run | +8.16 ± 0.49 (win 52.5%) | ~0.2 |

- The strongest player measured so far, and still rising at 64 simulations. Time per decision is estimated from match time, 12 threads and about 31 searched turns per seat.
- The search models the opponents as its own net, so a match against copies of itself flatters it; vs 4p-a is the fairer column.

### Style share: no effect from 0% to 60% at equal training (2026-12-12)

`brass/tools/run_curve.py`, 1 seat, 4,000 deals per checkpoint (each ± 0.15 / 0.19). 4p-cont (0%) and 4p-styles (30%) start from i2603 and differ only in the styles.

| Mean of i900, 950, 1000, 1030, 1060, 1090, 1110 | vs 3 × i2603 | vs 3 × 4p-a |
|---|---|---|
| 0% (4p-cont) | +1.24 | +0.42 |
| 10% (4p-styles10) | +0.99 | +0.27 |
| 30% (4p-styles) | +1.03 | +0.50 |
| 60% (4p-styles60) | +1.01 | +0.08 |

- No gain from the styles at equal training. Neighbouring checkpoints differ by up to ~0.5 VP, and there is one run per setting, so only large effects are visible.
- 4p-styles kept improving with more iterations: vs 4p-a +1.53 at i1500, +2.26 at i2500, +3.58 at i3375; vs i2603 +1.35, +1.67, +1.85. No 0% run of that length exists to compare.
- The sweep: `brass/ai/campaigns/styles-sweep.json`, 4p-styles10 (10%) and 4p-styles60 (60%), 1,112 iterations each (4 h 20 min side by side), otherwise the same.
- Rule set beforehand: compare the same seven-checkpoint means. A difference under 0.5 VP, or one that shows against only one opponent, counts as no effect. **Every gap is under 0.5 VP, so the share has no effect we can see.** 0% has the highest mean vs i2603 (by about 0.2).

### Long run: styles add nothing over plain PPO (2026-12-13)

4p-cont (0%) continued from i1114 to i3377 (`brass/ai/campaigns/cont-long.json`), same settings. Means of i3200, 3230, 3260, 3290, 3320, 3350, 3370, 4,000 deals each:

| | vs 3 × i2603 | vs 3 × 4p-a |
|---|---|---|
| 0% (4p-cont) | +1.32 | +3.06 |
| 30% (4p-styles) | +1.72 | +3.11 |

- Rule set beforehand: under 0.5 VP, or against only one opponent, counts as no effect. Both gaps are under it. The +0.40 vs i2603 shows at every one of the seven checkpoints, but not at i1500–3000, where 0% was ahead by 0.06–0.20.
- Head to head at i3370: 4p-cont alone vs 3 × 4p-styles −0.41 ± 0.15; 4p-styles alone vs 3 × 4p-cont −0.71 ± 0.16. Level, or 0% slightly ahead.
- So 4p-styles' lead over the other nets was its longer training.
- vs i2603 both runs are flat since about i2000 (+1.1 to +2.0), while vs 4p-a both keep rising (+1.5 to +3.4).
- It is still improving on itself, slowly. i3370 alone vs 3 × an earlier net, then the reverse (± 0.16): i1110 +0.46 / −3.01, i2000 +0.05 / −1.83, i2700 +0.37 / −1.61, i3000 +0.46 / −0.94.
- **Overnight to 2026-12-14 08:00:** 4p-cont went from i3377 to i6019, same settings. It is clearly stronger; the flat stretch vs i2603 ended after about i4500.

| 4p-cont, 4,000 deals | i3370 | i4000 | i4500 | i5000 | i5500 | i5900 | i5950 | i6010 |
|---|---|---|---|---|---|---|---|---|
| vs 3 × i2603 (± 0.16) | +1.39 | +1.83 | +1.86 | +2.24 | +2.75 | +2.63 | +2.66 | +2.45 |
| vs 3 × 4p-a (± 0.18) | +3.35 | +3.76 | +3.04 | +3.30 | +3.85 | +4.77 | +4.10 | +3.79 |

- i6010 alone vs 3 × an earlier net, then the reverse (± 0.16): i3370 +1.07 / −2.17, i4500 +0.68 / −1.29.
- **2026-12-14 09:39 to 2026-12-15 08:00:** 4p-cont went from i6019 to i12069, same settings (`brass/ai/campaigns/cont-day.json`). Still improving, mostly vs 4p-a.

| 4p-cont, 4,000 deals | i6010 | i7000 | i8000 | i9000 | i10000 | i11000 | i11500 | i12000 | i12060 |
|---|---|---|---|---|---|---|---|---|---|
| vs 3 × i2603 (± 0.16) | +2.45 | +2.89 | +2.41 | +2.68 | +3.13 | +2.86 | +2.84 | +3.52 | +3.53 |
| vs 3 × 4p-a (± 0.18) | +3.79 | +3.36 | +3.78 | +4.51 | +5.61 | +5.56 | +5.69 | +5.72 | +5.69 |

- i12060 alone vs 3 × an earlier net, then the reverse (± 0.16): i6010 +0.97 / −2.77, i9000 +0.66 / −1.45.
- **Queued 2026-12-15:** 24 h more of 4p-cont, starting when brass-pottery stops (service brass-cont-next, `brass/tools/cont_next.py`, `brass/ai/campaigns/cont-next.json`). It then measures the last net itself; results in `brass/data.nosync/bench/cont-next-summary.txt`.
- **Paused 2026-12-15 19:31 to 23:00** at the user's request: brass-pottery (stage 2 at iterations 1190–1298 of 1400) and the brass-cont-next queue were stopped cleanly; service brass-resume (`selfplay/tools/resume_at.py`) reloads both at 23:00.

### 2026-12-14: is noise what blocks learning from the search? No, at this data size (`brass/tools/average_probe.py`)

- 2,000 games of i2603 self-play, 20% of turn decisions searched, each 8 times at 64 simulations. Output `brass/data.nosync/bench/average-probe/`.
- Nets trained on one search vs the average of 8, on the same positions; last 500 games held out. `once` vs `avg-same` differ only in label noise; `avg`, `soft1` and `soft8` are the fuller versions.
- Rule set beforehand. Noise is the main problem if a net trained on averages (a) copies held-out changes at least twice as often as its single-search twin, each counted above the `self` control, and (b) gains at least +0.5 vs 3 × i2603 (the single-search nets got +0.25). Then a 24 h run with averaged targets is worth it; otherwise ordinary training.

| Net | Copies, held out | Copies, training | vs 3 × i2603 | vs 3 × 4p-a |
|---|---|---|---|---|
| start | 0 | 0 | 0 | −0.47 ± 0.20 |
| self (control) | 4.1% | 6.0% | −0.02 ± 0.09 | −0.59 ± 0.20 |
| once | 5.0% | 16.6% | +0.04 ± 0.09 | −0.47 ± 0.19 |
| avg-same | 4.5% | 16.6% | +0.09 ± 0.09 | −0.45 ± 0.19 |
| avg | 4.5% | 21.6% | +0.05 ± 0.09 | −0.47 ± 0.19 |
| soft1 | 5.4% | 16.7% | +0.06 ± 0.10 | −0.53 ± 0.20 |
| soft8 | 5.9% | 17.2% | +0.08 ± 0.09 | −0.51 ± 0.20 |

- Both parts of the rule fail, so no 24 h run with averaged targets.
- Averaging does clean the targets: on confident departures, two independent searches agree 56% of the time, two means of 4 agree 90%. The nets still copy them only where they were trained, not on new games.
- Limit: 1,500 training games. Whether far more games would generalise is untested.
- Mistake: `--wait` was skipped (the script took "no torch" as the sign of launchd's Python, which has torch 2.5), so this ran 23:38–04:47 beside the overnight run and roughly halved its speed. Simulation counts are fixed, so the results don't depend on CPU load. Fixed.

### Pottery restart test (designed 2026-12-14, runs from 2026-12-15 08:00)

Question: does the net avoid Pottery III because it is bad, or because it has never learned to use it? This is the first training run with `--starts` (D2).

**What 4p-cont i7290 does now** (`route`, 4,000 games per row, temperature 1, the net in every seat; margin of the followed seat in VP):

| Position | free | forced along the route | builds III when free |
|---|---|---|---|
| whole game | −0.1 ± 0.3 | −29.5 ± 0.7 | 0.0% |
| Pottery I just built | −0.6 ± 0.4 | −10.3 ± 0.4 | 0.1% |
| Pottery II just gone | −2.9 ± 0.4 | −4.3 ± 0.4 | 0.3% |
| Pottery III legal now | −4.0 ± 0.4 | −10.6 ± 0.4 | 0.9% |
| Pottery III just built | −7.9 ± 0.4 | – | – |

- III is not quite never built: 9 times in 46,000 recent games (i7240–7285).
- With III built the seat ends with 12.0 Pottery VP; I and III are worth 21 together. The net mostly leaves III unsold.
- Plan 3 is a poor source of starts. It forces Pottery I out so early that the seat is 19 VP behind already when I is built, which is most of the −30. Starts therefore come from positions 4p-cont reached itself (i7100–7239). Only the last steps to "III just built" are forced, and those games are not trained on.

**Runs** (`brass/tools/pottery_test.py`, campaigns `pottery-s1.json` and `pottery-s2.json`): 4p-pot-a and 4p-pot-b (two seeds) and 4p-pot-control, all from 4p-cont's last state, side by side at equal iterations.

1. Stage 1, 600 iterations: 15% of games start with Pottery III just built (5,000 positions).
2. Stage 2, 1,400 iterations, from stage 1's weights: 15% of games start at III just built, III legal, or II just gone, in equal parts.

The stages matter. The net builds III about 0.3% of the time it can, and at present that loses about 6 VP. Offering that choice before the net can sell the tile would teach it to avoid it, as with cotton.

**Rule, set before the runs.** Held-out positions come from later iterations (i7240–7285). Each restart run is compared with the control:

1. Learned to use it: with III just built, Pottery VP at least 2 above the control.
2. The route breaks even: from "Pottery I just built", forced − free has a 95% interval that reaches 0.
3. Chosen: at least 0.02 Pottery III+ per player-game in normal games (mean of seven checkpoints, stage 2 i800–1400).
4. Strength: (1 vs 3 × control − control vs 3 × it) / 2 over the same checkpoints, 4,000 deals each. ±0.5 VP or more counts.

| Outcome, in both seeds | Reading |
|---|---|
| 1 fails | The test failed to teach it; it says nothing about Pottery. |
| 1 passes, 2 and 3 fail | The net can use III and still rejects the route: evidence that it is weak, at least in this field. |
| 1 and 3 pass | It was a blind spot. Rule 4 says what it is worth. |
| 1 and 2 pass, 3 fails | About even, or not found yet: look at the trend before deciding. |

If the seeds disagree, the result is inconclusive. Rule 2 still uses the crude plan (take each step as soon as it is legal), so failing it alone proves little.

**Result (finished 2026-12-16 00:09; log `brass/data.nosync/bench/pottery-test.log`): rule 1 fails in both seeds, so the test failed to teach it and says nothing about Pottery.**

| | 4p-pot-a | 4p-pot-b | needs |
|---|---|---|---|
| 1. Pottery VP with III just built, vs control | +0.18 | +0.83 | +2 |
| 2. forced − free from "Pottery I just built" | −9.43 | −9.42 (control −9.77) | interval reaching 0 |
| 3. Pottery III+ per player-game | 0.0000 | 0.0001 | 0.02 |
| 4. strength vs control | −0.12 | −0.22 | ±0.5 |

- From "III just built" the restart nets end 0.6–1.1 VP better than the control (−7.85 and −7.36 vs −8.49, ± 0.39), so they learned a little, far short of rule 1.
- It was not too few games. Each run played about 90,000 games from "III just built" in stage 1 and 40,000 more in stage 2. All of the small gain came in stage 1 (Pottery VP 12.4 and 12.8 at i600, vs control 12.2), and stage 2 added nothing. Learning stalled; it didn't run out of time.
- So a bigger dose of the same thing is unlikely to help. First find out whether there is anything to learn.

### Pottery follow-up: is there more to get from Pottery III? (plan 2026-12-16; queued after brass-cont-next as service brass-pottery-oracle, `brass/tools/pottery_oracle.py`)

The restart nets end with about 12 Pottery VP after building III, of a possible 21 for I and III, and their seat finishes about 8 VP behind. Either III can't usually be sold from those positions (then the net is right and Pottery III is weak here), or it can and the net doesn't see how (a blind spot that training failed to fix). Search at play time is our strongest player (+8 to +10 VP over the plain net), so it is the oracle: if search can't do better from these positions either, there is probably nothing to learn.

**Step A, measure (no training).** Extend `route` with `--agent SPEC` for the followed seat (any agent spec, e.g. `search:NET@sims=64`); the other three seats stay the plain net. Also record, per free game, whether Pottery III was sold and, if not, why at game end: no link to a merchant that buys pottery, no beer in reach, those merchant spaces taken, or the game ended first. Run on the 1,000 held-out positions per cell (`starts/pottery-eval.jsonl`) with 4p-cont-final as the net:

| Followed seat | Cells |
|---|---|
| plain net (repeat of the test, as the baseline) | III just built, III legal, Pottery I built |
| search, 64 simulations | the same |
| search, 256 simulations | III just built only |

Built 2026-12-16. Under a forced plan a search seat picks among the plan's moves by the net's odds (`runner.rs`), as a net seat does; the blockers come from `brass::engine::sell_blocker`. A 6-position smoke test ran in 30 s on 3 threads, so the full run should take about 1 h. Output `brass/data.nosync/bench/pottery-oracle/`, log `bench/pottery-oracle.log`.

**Rule, set before running.** Compare search with the plain net on the same positions:

1. **Room to sell:** from "III just built", search (the better of 64 and 256 simulations) gets at least 2 more Pottery VP than the plain net.
2. **Route worth taking for a strong player:** from "III legal", search's forced − free (build III now vs play freely) is −1 VP or better. The plain net's is −6.
3. **Search wants it:** from "III legal", playing freely, search (64) builds III at least 10× as often as the plain net (0.3–0.5% now), and in at least 3% of games.

| Outcome | Reading | Next |
|---|---|---|
| 1, 2 and 3 fail | Even our strongest player gets little from Pottery III here: treat it as weak in this field and stop. | Nothing. |
| 1 passes, 2 fails | III can be sold, but building it still costs more than it returns. Weak, but for a different reason (cost, not selling). | Nothing, or look at which step costs the most. |
| 1 and 2 pass | A blind spot: search finds a line the net doesn't. | Step B. |
| 1 fails, 2 passes | Contradictory; check the blocker counts before deciding. | Decide then. |

Caveat: search uses the same net to judge positions, so it can share the net's blind spot. A failed rule means "not visible to the net or to search on it", not "proven weak". The blocker counts help: if most unsold III were blocked by the board (no link, no beer), the weakness is real.

**Step B, only if A shows a blind spot.** Teach the net the line search found instead of hoping PPO finds it. Two options to choose between then:
- Starts from the positions where search sold III, cut a few moves before the sale, so the selling moves are within reach of the trained policy (same `--starts` mechanism, about 1 day).
- A larger share of starts (50% instead of 15%) in a short branch, as a cheap first check (about half a day of Mac time).
Judged by the same four rules as the first test.

## Principles

1. **Measure the deviation gain.** In a 4-player symmetric game the useful exploitability number is how much one seat gains by best-responding to 3 frozen copies of the main net (the per-player NashConv term). It is defined for our margin objective, and it is exactly what "the slow opening is never punished" means.
2. **Diverse opponents must be competent.** Caricatures (scripted bots, high λ style rewards) teach the main net to beat caricatures. Keep a competence floor.
3. **Perturb starting positions, not the trained policy.**
   - Moves that are not trained on may come from anywhere: random play, biased play, another net, a replayed prefix.
   - Every move that is trained on is sampled from the trained policy with its true log-prob.
   - This is the honest version of the forced plan: it is fully on-policy from a different start state, and it avoids the logit drift that broke 4p-cotton.
4. **Keep it game-agnostic.** The game layer supplies descriptors (habits); the framework does the rest. New local maxima to test should need only a new descriptor, not new training code.

## Components

Cost estimates are working time for us, roughly. "Generic" means it goes in `selfplay/`; Brass supplies hooks.

### Measurement (build first: it judges everything else)

**M1. Habits (behaviour descriptors).**
- *Exists, Brass only:* `habits RUN`. It covers round-1 scout, round-2 develop, loans per era, each Pottery step, cotton, Manufacturer III+, double links, sells and money left at the end.
- *Generic:* a `Game` hook
  `fn habit_names() -> Vec<String>` + `fn habit(&self, action, out: &mut [f32])` (accumulated per seat during replay), and a `<bin> habits --log FILE` command.
- *Hook into training:* `ppo.py` runs it on each eval iteration's games, logs `habits` into `log.jsonl`, and flags coverage collapse: a habit's rate falling below a floor. Also run it on arena logs, so it covers mixed tables too.
- About ½ day.

**M2. Bench tables.**
- `arena` gets `--a-seats K` (1v3, 2v2, 3v1) and a `bench` tool.
- The tool plays the current net against a fixed set of frozen nets (4p-a, 4p-b, exploiters, BrassZero via the bridge) in 1-vs-3 lineups.
- It keeps the matrix M[i][j] = margin of i alone against 3 × j, and reports Nash-averaged and plain ratings.
- The fixed tables matter: ratings against a moving pool drift. The xbench service becomes one row of this.
- About ½ day.

**M3. Handover agents.**
- An agent spec that switches nets by game phase: `switch:NET_A@phase<2;NET_B`, with the phase supplied by the game (`Game::phase()`, e.g. canal round).
- "4p-a's opening, then 4p-b's mid-game" against 3 × 4p-b isolates the opening, which the cross-play above could not.
- This was a training lesson already (TRAINING_LESSONS.md, "handover by round").
- About 2–3 h.

**M4. Exploitability curve.** Comes from E1: the margin an exploiter reaches against frozen checkpoint k, plus its habits (what it found).

### Exploiters and the pool

**E1. Exploiter runs.**
- *collect:* generalise the past seat to `--opp SPEC --opp-seats N --opp-prob P`. Opponent seats are not recorded.
- *ppo.py `--exploit RUN`:* initialise from the target's net. Opponents are 3 × the target's latest net (refreshed every K iterations) or a fixed checkpoint. Only the exploiter seat is trained, so it needs about 4× games per iteration for the same records.
- *Dense credit (Minimax Exploiter, Bairamian et al. 2024):* load the frozen target in PyTorch and shape the exploiter's reward with the target's own value head. Use the potential-based form r_t = V_target(s_{t+1}) − V_target(s_t), from the exploiter's seat.
  - Potential-based with γ = 1, so it does not change which policy is optimal.
  - It gives credit on every move of a long chain instead of only at the game's end.
  - Python only.
- *Lifecycle (AlphaStar / TStarBot-X):*
  - Freeze into the pool when the deviation gain exceeds a threshold (e.g. +3 VP) or after a timeout.
  - Then reset to the current main.
  - Prefer inheriting exploiters whose margin is in a middle band over resetting all of them (TStarBot-X); short periods flood the pool with near-identical exploiters.
- About 1 day.

**E2. A pool with quality sampling.**
- The current pool is every 10th own net, sampled uniformly, one seat in 20% of games.
- Change it to a `league.json` of frozen nets: own past nets, exploiters, other runs' nets such as 4p-a, and logit-biased variants (D4).
- Sample by OpenAI Five quality scores or PFSP: weight f(p) = p(1−p) or (1−p)², with p = sigmoid(margin/σ) taken from the per-opponent margins `collect` reports in `done`.
- Opponents the main net already crushes stop being sampled. Persisted and resumable.
- About ½ day after E1's `--opp`.

### Diversity of situations and styles

**D1. Untrained prefixes (KataGo-style).**
- In a fraction of games, the first r decisions (r ~ exponential), or 1–3 decisions at a random point, are played at temperature 2 or ∞ (or by a biased or other net), and are not recorded.
- Everything after is normal training.
- `Setup` gets `explore: (from, to, temp)`, and the runner suppresses recording inside that window.
- This covers odd openings, e.g. no-scout openings for 4p-b.
- Cheap: about 2–3 h.

**D2. Restarts from interesting positions (Go-Explore).**
- A start position is just `(deal, action prefix)`: games replay exactly, so no state cloning is needed.
- An archive keyed by habit cells (e.g. "Pottery II developed away", "2 Cotton Mills built", "no scout by round 2") collects such prefixes from all logged games. Pottery II develops already exist in the logs about 0.1 times per player-game.
- 5–15% of games start from a sampled prefix (prefix unrecorded; play on-policy after it).
- Cells come from M1's habits, so new questions need only a new habit.
- This is the direct answer to "a chain nobody completes": it puts the net where continuing the chain is the obvious move, and the outcome trains the value head.
- About 1 day.

**D3. Style slots (NeuPL-lite, one net).**
- *Inputs:* a small conditioning vector c per seat, added to the trunk's stem (Linear(d_c, width), zero-initialised so existing weights load unchanged). Needed in nn.rs, model.py, the Record and shard field `cond`, and per-seat `cond` in Setup.
- *Slots:* slot 0 = main (pure margin, the only one deployed or evaluated). Other slots get margin + λ · w·descriptors, with weights over aux targets or habits, e.g. "pottery VP", "sell VP", "fewer loans".
- *Baseline:* the existing aux head (per-seat aux predictions) supplies the shaped part of the value, so no new head is needed.
- *Competence floor (DOMiNO-style):* anneal λ down while a slot's margin is below −X VP against main. Only slots above the floor become pool opponents.
- *Options (research survey):* RPBT risk-level conditioning (an expectile value target), or z-targets from a descriptor archive (MAP-Elites style).
- *Biggest change:* 1–2 days with Rust/PyTorch parity tests. *Risk:* slots interfering in a small 6×256 net; watch slot 0 on the bench tables.

**D4. Logit-biased opponents (Pluribus).** *Tested 2026-12-09: too weak with argmax nets (see above). Keep only for sampled play or as a probe.*
- Agent spec `net:PATH@bias=GROUP:x4`: multiply an action group's probabilities.
- No training. This gives different-style but still competent opponents (e.g. scout ×0.2, develop ×0.2, pottery ×4).
- Pool entries only; never trained on.
- About 1–2 h.

## Tests: the opening and Pottery (then anything else)

| Question | Instrument | Success signal |
|---|---|---|
| Is the scout opening exploitable? | M3: 4p-a's rounds 1–2 + 4p-b mid-game vs 3 × 4p-b. E1: exploiter vs frozen 4p-b, with its habits. | Handover ≥ 0, or an exploiter gains ≥ +3 VP while dropping r1 scout. |
| Does 4p-b's edge depend on the field? | M2: 1-vs-3 matrix over {4p-a, 4p-b, D4 variants, exploiters} | A non-transitive cycle, or a large spread in 4p-b's row |
| Is Pottery III viable? | D2 cells "Pottery II gone" / "Pottery I built". M1: pot III+ rate. D3 "pottery" slot margin. | Pottery III chosen freely from those cells, and the pottery slot's margin ≥ −3 VP once trained. |
| Did training improve? | M2 bench row + M4 exploitability | Main beats 4p-b in 1v3 both ways, and a new exploiter gains less against it than against 4p-b. |

## Suggested order

1. M1 (generic hook + logging), M2, M3: answers the opening question with existing nets, no training.
2. E1 + M4: one exploiter against frozen 4p-b. This is the first real exploitability number.
3. D1 + D4 + E2: cheap diversity and a quality-sampled pool, in a branch of 4p-b.
4. D2: restarts for chains (Pottery).
5. D3: style slots, only if 1–4 leave gaps.

**CPU.** 14 cores; three runs plus xbench share them until about 07:52 Dec 10. Measurement (1) runs between iterations at low cost. An exploiter run costs about as much as one training run.

## Relation to forced plans

`--plan` (4p-cotton) forces the trained policy and broke it once (logit drift to NaN). D1/D2 replace it: they perturb the start, never the trained moves. Plan support can be removed once D2 exists.

## Sources

The research survey, summarised:
- AlphaStar league and PFSP (Vinyals et al., 2019).
- TStarBot-X (2020): a league collapses without diversified exploiters.
- OpenAI Five quality scores (2019).
- Minimax Exploiter (Bairamian et al., 2024).
- NeuPL / Simplex-NeuPL (Liu et al., 2022).
- DOMiNO (Zahavy et al., 2022).
- RPBT (Jiang et al., 2024).
- KataGo appendix D (Wu, 2019).
- Go-Explore (Ecoffet et al., 2021).
- Approximate exploitability (Timbers et al., 2022).
- Nash averaging (Balduzzi et al., 2018).
- α-Rank (Omidshafiei et al., 2019).

Caveat: most guarantees are for 2-player zero-sum games, and leagues worked at very large compute.
