# FDN play run, 2026-12-16 (`fdn-play-night1`)

The first PPO run of the FDN play layer on the PC. It started at 23:33 and was meant to run for 9 hours. It stopped at 00:52, after 136 iterations (136,000 games), because of a Windows file-locking bug, since fixed in `b6d7d01`. This report covers what the 136 iterations show, with the crash set aside.

## Headline

**The policy learned the basics in 25 iterations and then stopped improving. The critic never learned anything usable.** By iteration 25 the net beat the heuristic bot 55% of the time and stayed at 55–58% to the end. From iteration 50 on, it was dead even with its own earlier versions.

The critic's explained variance on fresh games was below zero at every one of the 136 iterations (mean −0.13, best −0.007). The cause is overfitting. With 3 epochs over 1,000 games, the critic memorises each game's result. It then predicts new games with confidence close to ±2, the largest possible margin, and is right only about 71% of the time. A baseline that bad adds noise to the policy gradient instead of removing it. That is the most likely reason the policy stopped improving after iteration 25.

## Setup

| | |
|---|---|
| layer | `mtg-play`, FDN, 2 players, decks from 137k human decks |
| net | 256×6 trunk, 128 head, entity encoder, fresh start (no `--init`) |
| PPO | lr 3e-4 constant, 3 epochs, minibatch 4096, clip 0.2, entropy 0.01, vcoef 1.0, pvcoef 0.5, GAE λ 0.95, γ 1 |
| games | 1,000 per iteration; 20% of games have one seat played by a past net (`--past-every 10`) |
| reward | +1 win / −1 loss (draw 0); no auxiliary targets (`aux_names` is empty) |
| evals | every 25 iterations: 100 deals (200 games) vs the heuristic bot, and vs an earlier net |
| machine | PC, RTX 5070, 16 threads; Rust/PyTorch parity at most 1e-4 |

## What happened, iteration by iteration

| iteration | critic EV | vl | entropy | KL | clip | decisions/game | s/iteration |
|---|---|---|---|---|---|---|---|
| 1 | −0.007 | 0.346 | 1.09 | 0.0055 | 0.070 | 149 | 56 |
| 10 | −0.209 | 0.293 | 0.87 | 0.0067 | 0.079 | 86 | — |
| 25 | — | — | 0.60 | — | — | 86 | 29 |
| 50 | −0.164 | 0.196 | 0.41 | 0.0092 | 0.076 | 111 | 32 |
| 100 | −0.032 | 0.164 | 0.41 | 0.0223 | 0.133 | 123 | 34 |
| 136 | −0.073 | 0.161 | 0.39 | 0.0244 | 0.139 | 128 | 38 |

### Evals

| iteration | vs heuristic: win | margin | vs past net: win | which past net |
|---|---|---|---|---|
| 25 | 0.550 ± 0.065 | +0.20 ± 0.26 | 0.515 ± 0.055 | 10 |
| 50 | 0.585 ± 0.064 | +0.34 ± 0.26 | 0.475 ± 0.051 | 30 |
| 75 | 0.565 ± 0.059 | +0.26 ± 0.23 | 0.490 ± 0.048 | 30 |
| 100 | 0.545 ± 0.056 | +0.18 ± 0.22 | 0.475 ± 0.055 | 30 |
| 125 | 0.575 ± 0.064 | +0.30 ± 0.26 | 0.515 ± 0.041 | 100 |

The net was clearly ahead of the heuristic bot by iteration 25 and did not get further ahead afterwards. Against its iteration-30 self it was even at 50, 75 and 100. At 200 games, each eval is too coarse (±6 points) to see gains of 2–3 points, but there is no trend to see either.

### Games (48 sampled games every 2–3 iterations, `run_analyze.py`)

- **Games got short fast.** The turn counter fell from 28.0 per game at iteration 0 to 16.6 by iteration 25, then held at 15.5–18. This is the clearest thing the policy learned: attack and race.
- **Decisions per game fell, then rose again:** 149 at iteration 1, 81 at 20, back to about 128 by 60. Games stayed equally short in turns, so the net is making more decisions per turn: casting, targeting and attacking more. Collection got slower (28 s to 36 s) for the same reason.
- **Mulligans were learned early.** At iteration 0, 46% of hands were kept at 7 and 19% went to 3 or more mulligans. From iteration 10 on, 85–93% of hands were kept at 7.
- **Going first is about even:** 0.51 win rate on the play from iteration 10 on.
- **No caps:** every sampled game ended by the rules (`game_over`); none hit the time or object cap. The `abs_margin` of exactly 2.0 says the same about all 136k games: no draws at all.
- **Engine notes:** 12,520 over the run, about 92 per iteration out of about 130k decisions, and falling (129 at iteration 0, 22–84 at the end). 11,193 of them are one refusal, for Divine Resilience (already reported to the phase side). 1,242 are casts left with only "cancel" at mana payment (Burst Lightning 104, Stab 68, Infestation Sage 61, …). Too few to matter for learning.

## The critic

### How the critic is trained and measured

- **The critic** is a separate head on the shared trunk that also sees the opponent's hidden hand. It is trained to predict each seat's final score (±1), the Monte Carlo outcome, with weight `vcoef` 1.0. The policy's own value head (exported, used in play) is trained on the same target with weight 0.5.
- **The dashboard's `critic_ev`** is computed before the update, on the iteration's new games, which the net has not trained on yet. So it is an honest held-out number:
  `1 − var(real − v) / var(real)`, where `real` is the final margin (±2) and `v` is the critic's predicted margin.
- **`vl`** is the loss on the training data during the update, so it is an in-sample number.

These two numbers disagree completely. `vl` fell from 0.35 to 0.16; a constant guess of 0 would give 1.0, so in-sample the critic looks good. Held out, `critic_ev` stayed below zero the whole run.

### Fresh-game measurements (`mtg/tools/critic_diag.py`)

I played 2 × 1,000 new games with the final weights (iteration 136) and looked at the critic's predictions on them.

| measure | critic | policy value head |
|---|---|---|
| explained variance of the final margin | **−0.08** | −0.10 |
| correlation with the final margin | 0.40 | 0.39 |
| mean \|predicted margin\| (largest possible: 2) | **1.70** | — |
| MSE (predicting 0 everywhere scores 4.0) | 4.33 | — |

**It is overconfident, not blind.** The correlation of 0.40 means it carries real information. A calibrated critic with that correlation would have an explained variance of about 0.16. But it puts 79% of decisions in the two extreme bins:

| predicted margin (bin mean) | actual margin (mean) | decisions |
|---|---|---|
| −1.94 | −0.84 | 55,176 |
| −1.27 | −0.17 | 6,079 |
| −0.75 | −0.04 | 4,801 |
| −0.25 | +0.09 | 4,378 |
| +0.25 | +0.23 | 4,253 |
| +0.76 | +0.26 | 4,569 |
| +1.27 | +0.32 | 5,564 |
| +1.95 | +0.93 | 53,268 |

When it says "certain loss" (−1.94), the seat loses about 71% of the time.

**It is worst where nothing can be known yet.** Explained variance by how far through the seat's decisions the game is:

| stage of the game | critic EV | correlation |
|---|---|---|
| first 20% | −0.53 | 0.12 |
| 20–40% | −0.32 | 0.25 |
| 40–60% | −0.11 | 0.38 |
| 60–80% | +0.14 | 0.53 |
| last 20% | +0.41 | 0.68 |

At the mulligan decision its explained variance is −0.48. Before a card is played it is already predicting a near-certain result.

**A four-number regression on life totals beats it.** A least-squares fit of the margin on life difference and game stage, fitted on one batch and tested on the other, has explained variance 0.18 (0.38 late in the game). The critic's is −0.08.

### Why: it memorises the training games

The test: take the iteration-136 net, train a copy on the value losses only, the way ppo does (Adam, lr 3e-4, minibatch 4096, gradient clip 1.0), on batch A. After each epoch, score it on batch A and on held-out batch B.

| epochs on batch A | train vl | train EV | held-out vl | held-out EV |
|---|---|---|---|---|
| 0 | 0.995 | 0.00 | 1.081 | −0.08 |
| 1 | 0.069 | **0.93** | 0.979 | **+0.02** |
| 2 | 0.008 | 0.99 | 1.057 | −0.06 |
| 3 (ppo's setting) | 0.002 | 1.00 | 1.096 | −0.10 |
| 6 | 0.0005 | 1.00 | 1.115 | −0.11 |

After one epoch the critic fits the training games almost perfectly (EV 0.93), and the held-out games barely move (+0.02). More epochs fit the training games further and make the held-out games worse. That is memorisation, and it happens within a single PPO update.

Other settings, each from the same starting point:
- **lr 3e-5:** held-out EV peaks at +0.07 after 3 epochs, then falls back to −0.02 by epoch 6.
- **Weight decay 0.1 (AdamW):** essentially the same curve as lr 3e-4.

Why memorising is easy here: every decision in a game carries the same label, and the inputs identify the game. Each game has about 130 decisions and the same ±1 outcome for all of them. The sparse inputs include my remaining library (my decklist), what I have seen of the opponent, and, for the critic, the opponent's hidden hand. Decks come from 137k human decklists, so in practice each game has a unique pair of decks. One iteration therefore gives about 1,000 independent labels, each with an obvious fingerprint, and a 256×6 net with per-card embeddings learns 1,000 fingerprints in one epoch.

### What that does to training

- **The baseline makes the policy gradient noisier.** An explained variance below zero means `var(outcome − critic) > var(outcome)`, so subtracting the critic adds variance instead of removing it. GAE with λ 0.95 builds every advantage out of these critic values, so the policy update is mostly fitting noise. That fits the plateau from iteration 25: the policy picked up the large, obvious lessons (keep 7, attack, race) that survive noisy advantages, and nothing finer.
- **The trunk takes most of the damage.** The policy, critic and value head share it, and the value losses carry 1.5 times the policy's weight (`vcoef` 1.0 + `pvcoef` 0.5). Much of what the trunk is asked to learn each update is "memorise these 1,000 games". I haven't measured how much this hurts the policy's features; separating the critic (suggestion 3) would show it.
- **The exported value head has the same problem** (EV −0.10, correlation 0.39). Anything that reads values at play time, such as search, would be misled the same way.

## Other things worth knowing

- **Entropy fell quickly** (1.09 → 0.65 by iteration 20 → 0.41 by 50, flat after) while KL and the clip fraction doubled (0.006 → 0.024 and 0.07 → 0.14). The updates are getting bigger while the policy gets sharper. That's within normal range for now, but noisy advantages pushing a sharp policy around is how runs drift.
- **The evals are too small for the question now being asked.** 200 games gives ±6 points. Against the heuristic bot that was enough to see the early gain; against its own past self it can't tell a plateau from slow progress.
- **Speed:** 56 s per iteration at the start, 29–38 s from iteration 25 (shorter games), and the update is only 1.1–2.6 s. Collection is about 95% of the time. About 100 iterations an hour on the PC alone.

## Suggestions

In order of expected payoff. The first three are about the critic, and I'd do them before anything else, because nothing else can be judged while the baseline is noise.

1. **Train the value heads on much more data than one iteration.** Keep a rolling buffer of the last 10–20 iterations' (state, final outcome) records and train the critic and value head on it, while the policy loss stays on the current iteration. That is 10–20k games with distinct fingerprints instead of 1,000. The labels from older policies are slightly off-policy, which matters far less than memorisation. This is the structural fix; the next two only limit the damage.
2. **Stop the value fit when held-out games stop improving.** Hold out 10% of each iteration's games from the value loss and stop value updates once the held-out loss rises (by the test above, after 1 epoch at lr 3e-4). Log the held-out EV next to `critic_ev`, and put the in-sample-versus-held-out gap on the dashboard so this is visible as it happens.
3. **Take the memorisation pressure off the shared trunk.**
   - Give the critic its own small trunk, or stop its gradient at the shared trunk.
   - Lower `vcoef`/`pvcoef` (for example 0.25/0.25) so the policy gradient dominates the shared features.
   - Bound the outputs (tanh per seat), so the critic cannot claim more than certainty.
   - Try dropout on the sparse deck inputs (my library, opponent seen, opponent's hand) for the value heads only, since those are the fingerprint.
4. **Until the critic is fixed, don't let it hurt the policy.** For example: if the held-out EV is ≤ 0, compute advantages against a constant baseline (outcome − mean), i.e. plain REINFORCE with per-batch normalisation. Or use λ = 1 with the critic shrunk toward 0 by its measured EV. Either is cheap and can be switched off once the critic is fixed.
5. **Add auxiliary targets for the trunk.** `aux_names` is empty for play. Final life difference, turns until the game ends and cards in hand at the end give the trunk dense, per-decision targets that generalise. These stay as separate heads, so the value target remains win/loss only (see `TRAINING_LESSONS.md`, "Pick one. Never blend them").
6. **Bigger evals vs the past net.** 500 deals (1,000 games, about ±3 points) every 50 iterations, against a fixed panel instead of the most recent past-pool net, so the curve can show slow progress.
7. **Things not to change yet:**
   - **Entropy:** on Brass (`reports/Overnight PPO results 2026-12-06.md`), entropy 0.03 and 0.05 both did worse than 0.01.
   - **Games per iteration:** 4,000 games per iteration did worse than 1,000 at equal games.

   The fast entropy drop here is more likely a symptom of the noisy advantages than its own problem. Revisit once the critic's held-out EV is positive.
8. **Engine:** the Divine Resilience refusal is 90% of all notes. It is harmless to training (the move is struck and the seat decides again) but worth fixing on the phase side. The cancelled casts at mana payment (Burst Lightning, Stab, Infestation Sage) may be worth a look too, as a group.

### How to tell whether a fix works

Rerun `mtg/tools/critic_diag.py` on the new run's latest weights:
- held-out EV at the last stage above +0.4;
- overall EV above 0, ideally above the life-total baseline's 0.18;
- the extreme calibration bins pulled in toward the diagonal.

On the dashboard, `critic_ev` should go positive within the first 20–30 iterations and stay there. Then check whether the eval vs the past net goes back above 0.5.

## Reproduce

```
python3.12 mtg/tools/critic_diag.py mtg/data.nosync/runs/fdn-play-night1 OUT.json 1000
```

It plays 2 × 1,000 games and trains three throwaway copies of the net: about 6 minutes on the PC. The run's logs are in `mtg/data.nosync/runs/fdn-play-night1/`:
- `log.jsonl`: one row per iteration;
- `eval/`: the arena evals;
- `analysis/games/`: the sampled-game summaries;
- `notes/`: engine refusals and caps.
