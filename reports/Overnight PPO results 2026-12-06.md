# Overnight PPO results (2026-12-05 evening to 2026-12-06 07:40)

All numbers are 2-player core games. "vs their net" is our raw policy (argmax, no search) against the bmboucher net via xarena. Margins are our points minus theirs; ± is a 95% interval.

## Headline

**PPO is now our strongest approach, and it is still improving.** ppo1 uses pure self-play, policy-only collection, a margin reward and a 256×6 net. After 1.47M games (about 13.5 hours) its raw policy is at **−7.2 ± 1.2 vs their net, with a win share of 0.32**. Our best MCTS agent, c4a gen 7 with 200 sims, was −18.2.

## Morning evaluation: latest net of every run, 400 games each vs their net

| run | what differs from ppo1 | iteration | games trained | margin | win share | our score / theirs |
|---|---|---|---|---|---|---|
| **ppo1** | — (entropy 0.01, 256×6, 1000 games/iteration) | 1473 | 1.47M | **−7.2 ± 1.2** | 0.32 | 80.2 / 87.4 |
| ppo-e03 | entropy 0.03 | 700 | 0.70M | −11.2 ± 1.2 | 0.21 | 77.3 / 88.6 |
| ppo-e05 | entropy 0.05 | 710 | 0.71M | −11.3 ± 1.1 | 0.20 | 76.3 / 87.6 |
| ppo-b4 | 4000 games/iteration | 192 | 0.77M | −12.7 ± 1.1 | 0.17 | 75.5 / 88.2 |
| ppo-big | 512×8 net | 380 | 0.38M | −15.9 ± 1.2 | 0.15 | 72.7 / 88.6 |

The table mixes runs of different lengths. The fair comparison is at an equal number of games, below.

## Learning curves by games trained

Each cell is the mean of the 100-game evaluations vs their net in that window.

| games trained | ppo1 | ppo-e03 | ppo-e05 | ppo-big | ppo-b4 |
|---|---|---|---|---|---|
| 0–200k | −32.0 | −30.5 | −32.3 | −27.8 | −31.9 |
| 200–400k | −16.9 | −18.2 | −18.4 | −19.0 | −19.2 |
| 400–600k | −12.5 | −13.3 | −14.3 | — | −16.9 |
| 600–800k | −11.1 | −12.1 | −11.8 | — | −13.5 |
| 800k–1.0M | −9.9 | | | | |
| 1.0–1.2M | −9.0 | | | | |
| 1.2–1.4M | −8.2 | | | | |

ppo1's improvement is slowing: about 1 point per 200k games now, against 5 points per 200k at 400k games. It has not stopped.

## What each experiment showed

1. **Search adds almost nothing on top of the PPO net** (`ppo1-search-sweep`). On ppo1 at iteration 425, paired over the same games, 32 sims gained +0.3 ± 1.1, 200 sims +0.7 ± 1.5 and 800 sims +0.5 ± 2.5. For c4a, going from policy to 200 sims was worth +11. The PPO policy is sharp, and its value head is not accurate enough for search to overrule the policy.
2. **PPO beats our best MCTS agent directly** (`ppo1-vs-c4a`, 400 games). ppo1 at iteration 750 with its raw policy scored +15.9 ± 1.2 vs c4a gen 7's raw policy (win 0.92). It scored **+6.3 ± 1.2 vs c4a gen 7 with 200-sim search** (win 0.66).
3. **More entropy does not help** (`ppo-entropy-sweep`). At 0.03 and 0.05 the policy stays looser: normalised entropy at iteration 700 is 0.43 and 0.54, vs about 0.3 for ppo1. The runs learned no faster, ending 0.5–1 point behind ppo1 at the same games. Both runs were stopped at iteration ~710.
4. **A bigger net does not help yet** (ppo-big, 512×8). It was level with ppo1 at equal games (−19.0 vs −16.9 at 200–400k; −15.9 at 380k vs ppo1's −15.5 at 375k). Each iteration takes about 1.5× as long. Size could still matter later, once ppo1 levels off. Nothing so far says it does.
5. **4000 games per iteration is slightly worse per game** (ppo-b4). It is 1.5–4 points behind ppo1 at equal games. Its gradient steps per game are the same as ppo1's, but its policy is refreshed 4× less often. Fresher data per update matters more than larger batches.
6. **Value-head fitting is not the bottleneck on MCTS data** (`value-fit-c4a`, from yesterday evening). No training change to c4a's value head moved R² by more than 0.01: more value weight, no dropout, per-game weighting, a 512×8 net, 3× longer training. The gap to the noise ceiling (rounds 3–4: 0.71/0.85 vs 0.98/1.00) comes from the data or the position encoding, not the training recipe.

## State of the machine at 07:40

- **Running:** ppo1 (iteration ~1480), ppo-big (~390) and ppo-b4 (~195). They share the GPU. None is supervised by the watchdog. Each resumes with `nohup python3 train/ppo.py --run NAME >> data/runs/NAME.out 2>&1 &` and stops with `kill -INT $(cat data/runs/NAME/ppo.pid)`.
- **Stopped:** ppo-e03 and ppo-e05. All c-runs and c4a remain stopped.
- **Records:** everything is in the experiment log (`tools/explog.py list`), `wingspan/RUNS.md` and memory. Evaluation games are in `wingspan/data.nosync/experiments/overnight/`, `ppo1-search/` and `ppo1-vs-c4a/`.
- **Nothing is committed.** New uncommitted code: `src/bin/ppo_collect.rs`, `train/ppo.py`, `src/bin/diag.rs`, plus the xarena `--handover-frames` change.

## Questions for 9 am

1. **Is ppo1 the main line now?** If so, the remaining 7-point gap to their net needs one of these:
   - keep training (about 1 point per 200k games, ~3 hours);
   - a learning-rate schedule, since lr is constant 3e-4 and annealing typically helps a converging PPO policy;
   - give ppo1 the whole GPU by stopping ppo-big and ppo-b4, which roughly doubles its speed.
2. **Stop ppo-big and ppo-b4?** Neither beats ppo1 at equal games. ppo-big could be resumed later as a fine-tune from a strong policy instead of from scratch.
3. **Extend to 4 players and other sets.** PPO's speed advantage should matter more there. ppo_collect already takes `--players` and `--sets`.
4. **Gap analysis vs their net.** The r1 ablation and the handover tests showed where c-runs lost points. Rerunning them on ppo1 would say whether the remaining 7 points sit in one decision type, which would point to an encoding gap.
5. **Commit the PPO code** (ppo_collect, ppo.py, diag) once you have looked at it.

## Addendum (11:30): decisions from 9 am, and the gap analysis

**Decisions taken.**
- ppo1 is the main line. It resumed at iteration 1714 with the whole machine (12 threads) and lr annealed linearly from 3e-4 to 3e-5 over 1500 iterations (about 7 h).
- ppo-big and ppo-b4 are stopped.
- The PPO code is committed as `f6ebb53` on `wingspan-engine`, not pushed.

**Where ppo1 loses its points** (`ppo1-gap-analysis`; ppo1 iteration 1700 vs their net, 600 games per arm, paired deals). In each arm their net plays one group of our decisions:

| their net plays | margin | gain over ppo1 alone |
|---|---|---|
| nothing (ppo1 alone) | −6.2 ± 1.2 | — |
| everything (sanity) | 0.0 | +6.3 ± 1.3 |
| setup | −6.2 | +0.0 ± 1.1 |
| action choice | −6.2 | +0.1 ± 1.3 |
| bird play (bird, habitat, payment) | −5.8 | +0.4 ± 0.8 |
| gathering (dice, cards, eggs, powers, discard) | −4.0 | +2.2 ± 1.1 |
| — egg placement only | −5.7 | +0.6 ± 0.7 |
| — powers and brown offers only | −5.4 | +0.8 ± 0.8 |
| round 1 | −4.8 | +1.5 ± 1.3 |
| rounds 1–2 | −3.2 | +3.0 ± 1.3 |
| rounds 1–3 | −1.6 | +4.6 ± 1.3 |

- **The gap is spread evenly over the game:** about 1.5 points per round.
- **The gap is not in any one decision type.** The groups add up to only +2.7 of the +6.3. The rest appears only when one player makes all the decisions, so it lies in how decisions fit together into a plan, not in any one kind of decision.
- **Gathering is the largest single piece** (+2.2), and no other group reaches 0.5.
- **There is no sign of a localised encoding hole.** That points to more training, or more net capacity later, rather than a fix to the inputs.
