# 02. How good is the draft's reward?

2026-12-22. The four-arm games of section 0 are in (results right below its rules). The other two queued steps were dropped.

- S = the linear deck scorer. S*(pool) = its score for the best deck the pool can make = the draft reward.
- "Points" = percentage points of win probability. "Gain" = log-loss gain over a coin flip per game, in nats, after rescaling the scorer to the test games.
- Brackets and ± are 95% intervals.

> **Caveat for every card and deck value here.** The players that made all these labels cannot attack with a subset of
> their creatures (only nobody, one, or everybody) and cannot make more than one block per combat. So the scorers measure
> what wins in *that* game. Wide boards are probably overrated, evasive and defensive cards underrated. Section 6 has the
> "before" picture. Once full combat is in, the scorer has to be refitted on new games, and the old ones have to earn their weight again.

## Answer so far

1. **The linear scorer is good enough.** On ordinary decks it correlates 0.978 [0.972, 0.981] with true deck strength, on 6,000 decks it never saw. Card pairs, finer counts and a DeepSets net bring that to 0.984.
2. **"2.4 points better than a coin" was a unit slip.** It is 0.024 nats: a typical predicted edge of about 11 points per game, and close to the most any deck-only predictor could get.
3. **Among the trained drafter's own decks there is much less to see.** Their true strengths differ by 6.2 points (standard deviation), against 10.2 for ordinary decks. The ceiling for the gain drops from 0.044 to 0.016. The scorers of the time got just over half of that, the last refit about 80%.
4. **S*(pool) is the right kind of reward.** It has no game luck in it, and it is far cheaper per unit of information than real games (section 5). What hurts is the error in S. Every draft of a cycle shares it, so the drafter does not average it out. It exploits it.
5. **That is the likely reason why the draft stopped** (not proven: no drafter was trained on a better scorer yet). Every scorer after cycle 1 rested on only 154,000 games. The last one promised its own drafter +2.7 points; real games gave −4.1. A scorer that shared no games with the reward predicted both rejections and fitted all eight later gates within their noise (section 3).
6. **Purpose-made label games were not needed.** The play layer's own training games give a scorer that is at least as good, for nothing. That saves 82 of the 250 minutes of a cycle.
7. **Whose games the scorer learns from matters more than its form.** Games by the pre-run play net are stale: added at full weight they make the scorer worse.

## 0. Rules set before the last steps (written 19:48; last changed 20:45, when arms B and D were added; no game of any version had been played)

One run of 30,000 distinct games. Final play net, best move, 4,608 decks in four equal arms. Expected precision: ±1.2 points for each comparison.

- **A** the final drafter's 1,152 decks as built (by the last refit)
- **B** the same decks with the weakest spell swapped for one more basic land
- **C** 1,152 decks by the cycle-0 drafter
- **D** the pools of A, built by the free-label scorer (`s-pooled.json`: the play training games, with the last refit as a prior worth 30,000 games). On average 1.6 cards change, and the 16-land decks get a 17th land.

| Predicted by | A vs C | B vs A | D vs A |
|---|---|---|---|
| Free labels, with prior | 0.462 | 0.524 | 0.519 |
| Last refit | 0.493 | 0.490 | 0.490 |
| s0 | 0.449 | 0.506 | 0.516 |

| Question | Rule |
|---|---|
| A vs C: did the drafter improve after its first step? | At 0.48 or less with the interval below 0.49: it went backwards, and the thin refits steered it wrong. At 0.49 or more: the free labels misjudge the new decks, and labels from the newest decks are a must |
| D vs A: does the free-label scorer make better decks from the same pools? | At +1 point or more with the interval above 0: yes, use it. At 0 or less: free labels do not help where it counts. In between: open, the test at the end settles it |
| B vs A: does one more land help? | At +1.5 or more with the interval above 0: the last refit's land weights are wrong, and the 16-17 land limit taken from human decks costs real strength. At 0 or less: the free labels overrate lands on drafted decks |
| Inside A: how much do decks from the same packs differ in truth, and how much of it does S see? | If S's correlation with true strength inside the same packs is below 0.8, the scorer limits the draft. If the true spread inside the same packs is below 3 points, better rewards are not worth much |
| Every cycle's drafter against the one before it: which scorer predicted the real gates, above all the two rejected drafters (0.477 and 0.459)? | The scorer that ranks those two below the accepted one is the one to use |

**Results** (30,000 games, 2026-12-22 00:20):

| Comparison | Real games | Free labels said | Last refit said | By the rule |
|---|---|---|---|---|
| A vs C: final drafter vs the drafter after cycle 0 | **0.472 ±0.013** | 0.461 | 0.494 | at 0.48 or less, interval below 0.49: **the drafter went backwards** |
| D vs A: A's pools, built by the free-label scorer | **0.513 ±0.011** | 0.520 | 0.490 | +1 or more, interval above 0: **use the free-label scorer** |
| B vs A: one more basic land | 0.511 ±0.011 | 0.524 | 0.490 | below +1.5: open |
| D vs C (no rule set) | 0.485 ±0.012 | 0.481 | 0.484 | the better builder wins back about half |

Inside A, decks from the same packs differ by 4.4 points [3.2, 5.4]. The last refit's correlation with that is 0.95 [0.81, 1.21], the free labels' 0.86 [0.73, 1.12].
So the last refit ranks one drafter's decks well and misses the error they all share. A and C differ in packs and builder too, so A vs C judges drafter
and builder together. The last question was not tested.

## 1. The ceiling

How: a deck's results vary more than luck alone explains. The excess is the true spread of strength. That spread fixes the best
possible gain and AUC. (Method of moments, pods as clusters, about 8 games per deck. The scorer in the last column was held out by batch.)

| Decks (judge) | Decks | True spread of win probability | Ceiling: gain, AUC | Additive scorer reaches |
|---|---|---|---|---|
| Pretrained drafter, sampled (gae08) | 211,200 | 10.2 points | 0.0436 [0.0425, 0.0447], 0.666 | 0.0412 ±0.0006 = 94% |
| Heuristic (gae08) | 9,600 | 10.2 | 0.0438 [0.0389, 0.0488] | 0.0549 ±0.0084, at the ceiling |
| Pretrained, sampled (cycle 0) | 12,000 | 10.7 | 0.0480 [0.0433, 0.0527] | 0.0419 ±0.0027 = 87% |
| **Trained, cycle-0 drafter** (cycle 1) | 6,000 | **6.2** [5.2, 7.1] | **0.0158 [0.0111, 0.0205], 0.600** | see below |

| Scorer on the trained decks (19,768 games) | Fitted on | Gain | Correlation with true strength | Share of variance |
|---|---|---|---|---|
| 17Lands (yardstick only) | human games | 0.0040 ±0.0012 | 0.50 [0.42, 0.60] | 25% |
| s0 | 818k games, ordinary decks | 0.0088 ±0.0020 | 0.73 [0.64, 0.85] | 53% |
| s-c01, the next refit | 767k games, ordinary decks | 0.0095 ±0.0021 | 0.76 [0.67, 0.89] | 58% |
| Last refit | 154k games, trained decks | 0.0128 ±0.0023 | 0.87 [0.78, 1.01] | 76% |

- So the thin signal is mostly Magic, not the scorer. When all decks are decent, decks decide little.
- Matchups add next to nothing: at most 0.0003 ±0.0001 nats on 283,000 games.
- **Decks did not matter more as play improved.** The true spread was 11.0 points in the first 100 play iterations and 10.8 in the last 166. This can change with full combat.

## 2. Richer scorers

Data: the play run's own 1.57M self-play games on 30,000 decks, 105 per deck. Fitted on 4/5 of the decks, tested on the other 6,000
(62,458 games between two unseen decks). Ceiling there: gain 0.0505, AUC 0.678.

| Scorer | Gain | Against additive | AUC | Correlation with true strength |
|---|---|---|---|---|
| Additive (today's form) | 0.0471 ±0.0023 | | 0.671 | 0.978 [0.972, 0.981] |
| + finer curve, land and colour bins | 0.0473 | +0.0002 ±0.0001 | 0.672 | 0.980 |
| + all card pairs | 0.0473 | +0.0002 ±0.0001 | 0.672 | 0.982 |
| + DeepSets net on card vectors | 0.0476 | +0.0005 ±0.0002 | 0.672 | 0.983 |
| + pairs and DeepSets | 0.0476 | +0.0005 ±0.0002 | 0.672 | 0.984 [0.979, 0.987] |

- The additive scorer misses 5.5% of the variance. The best model recovers 22% ±3% of that. A rank-8 factorisation machine does no better than the pairs.
- **On new decks the extras add nothing.** I scored 36,000 pod games of the final play net with the same corrections. On the final drafter's decks (11,255 games) the bins gave −0.0001 ±0.0003, the pairs +0.0001 ±0.0002, DeepSets −0.0001 ±0.0004. On the cycle-0 drafter's decks (19,768 label games) bins and DeepSets had gained 0.0006 and 0.0005 (±0.0003), so that did not repeat.
- So keep the linear form. A richer net is not worth its complexity now.

Learning curve of the additive scorer (same test games):

| Games fitted | 3,000 | 10,000 | 30,000 | 100,000 | 300,000 | 1,007,000 |
|---|---|---|---|---|---|---|
| Gain | 0.0052 | 0.0342 | 0.0425 | 0.0460 | 0.0469 | 0.0471 |

100,000 games are enough for ordinary decks. Telling similar decks apart takes more (section 5).

**The weights mean what they say, on average.** They come from whole decks, so a card could get credit for its company. The card-swap pilot is a randomised check:
990 times a random spell became a basic land, same deals. If the weights are causal, the swap's value falls by 0.234 win probability per logit of the lost card.
Measured: 0.202 [0.110, 0.290] with the free-label weights, 0.229 [0.129, 0.329] with the last refit.

## 3. A free scorer: not the value head, but the games

**The value head knows about 60% of what the linear scorer knows.** (20,000 self-play games by the final play net.)

| Predictor at the first decision | Gain | AUC |
|---|---|---|
| Value head, deck only (mean of 16 random opening hands) | 0.0189 ±0.0026 | 0.606 |
| Value head with the real opening hands | 0.0372 ±0.0037 | 0.654 |
| Last refit of S | 0.0360 ±0.0036 | 0.648 |
| S + value head, deck only | 0.0361 ±0.0036 | 0.648 |

- Correlation with true strength: 0.78 [0.76, 0.79] on the very decks it trained on (the additive scorer: 0.99), 0.54 [0.45, 0.64] on the trained drafter's decks. Added to S it gives nothing.
- So the critic misses deck strength that a 300-number linear fit finds in the same games. **Feeding S to the critic would still not help play training much.** It matters only in the first turns: over all 1.6M decisions the explained variance goes from 0.315 to 0.316 with S of the mover's own deck, and to 0.327 with both decks (possible for a training-only critic).

**The play layer's training games are free labels.** The log holds the deal, and the deal fixes both decks. The test below uses 36,000 real
pod games by the final play net, on decks of the final drafter (D) and the heuristic (H). None of them was in any fit.

| Scorer fitted on | Games | D-D (11,255) | D-H (13,474) | H-H (11,248) | All |
|---|---|---|---|---|---|
| **Same number of games, different players** | | | | | |
| Label games by the pre-run play net (gae08) | 102k | 0.0120 | 0.1095 | 0.0414 | 0.0568 |
| Play training, iterations 0-200 | 102k | 0.0143 | 0.1145 | 0.0451 | 0.0613 |
| Label games of cycle 0 (iteration 24) | 102k | 0.0157 | 0.1165 | 0.0450 | 0.0625 |
| Play training, iterations 200-600 | 102k | 0.0166 | 0.1171 | 0.0464 | 0.0634 |
| Play training, iterations 1,600-1,966 | 102k | 0.0171 | 0.1184 | 0.0468 | 0.0642 |
| **What the run had, and what it could have had** | | | | | |
| Label games of cycles 0-1 | 141k | 0.0171 | 0.1174 | 0.0464 | 0.0637 |
| The run's last refit, after nine cycles of label games | 154k | 0.0177 | 0.1188 | 0.0453 | 0.0641 |
| All play training games, **no label games at all** | 1.0M | 0.0175 | 0.1184 | 0.0478 | 0.0647 |
| Cycles 0-1 + play training games | 1.15M | 0.0181 | 0.1192 | 0.0477 | **0.0652** |
| Cycles 0-1 + the 818k pre-run label games at full weight | 0.96M | 0.0147 | 0.1144 | 0.0442 | 0.0606 |

(Differences between rows carry about ±0.0010 in the last column. The last two rows against "cycles 0-1": +0.0014 ±0.0006 and −0.0031 ±0.0011.
The pods are paired Swiss style, so I used them to compare scorers, not to measure the spread of strength.)

- **Nine cycles of label games (12.6 h, report 01) ended where one 102k slice of late training games ends.** Old decks were no handicap: these training games were all on pre-run decks.
- **Old evidence can hurt.** The pre-run games add nothing at a small weight and do harm at full weight. Games by this run's own nets are safe to keep. (Report 01 finds the same.)
- Stronger shrinkage of rare cards does not help either (−0.0003 ±0.0003 to −0.0009 ±0.0005).
- **Tool:** `mtg/tools/scorer_free.py` fits a scorer from a play run's logs and writes a file the draft can load. It stops if the deck file is not the one the run used. `--prior` takes an older scorer and finds its weight by itself, on decks outside the fit. For s0, with 818k pre-run games behind it, it chose a weight of 30,000 games.

**The free scorer would have called both rejections. The run's last scorer promised a gain instead.** For each cycle I let the new drafter draft against
the accepted one (1 seat against 7, 100 sets of packs, 800 drafts; both sides built by the last refit) and asked each scorer for the win rate (sampling error ±0.6 points).
"Real" is the run's own gate (±1.5 points).

| New drafter vs accepted | Real games | Free-label scorer | The run's last refit | s0 |
|---|---|---|---|---|
| i01060 vs i00650 | 0.514 | 0.503 | 0.514 | 0.461 |
| i01460 vs i01060 | 0.500 | 0.499 | 0.514 | 0.490 |
| i01860 vs i01460 | 0.486 | 0.506 | 0.500 | 0.495 |
| i02275 vs i01860 | 0.500 | 0.500 | 0.506 | 0.501 |
| i02675 vs i02275 | 0.496 | 0.488 | 0.502 | 0.500 |
| i03080 vs i02675 | 0.502 | 0.508 | 0.496 | 0.500 |
| **i03480 vs i03080 (rejected)** | **0.477** | **0.486** | 0.498 | 0.489 |
| **i03890 vs i03080 (rejected)** | **0.459** | **0.456** | **0.527** | 0.480 |
| Misfit (chi-square, 8 expected) | | **9.9** | 82 | 49 |

- "Nothing changed" (0.500 everywhere) has a misfit of 43. So the free scorer saw real differences, and at about the right size. Its worst miss is i01860 (2.4 standard errors).
- The last drafter was trained on the last refit. That scorer promised +2.7 points, the games gave −4.1. A scorer that never trained it told the truth.
- **So never judge a drafter by the scorer that trained it.** Fit two scorers on separate halves of the free games: train on one, judge with the other. That judge costs nothing, and here its errors were no larger than the noise of the gate games.
- The free games of iterations 0-350 alone do as well (misfit 9.7). They existed before the second cycle began.
- **Checked with two separate halves** of the free games (786,000 each, `scorer_free.py --half 0|1`). As judges they give 0.486 / 0.459 and 0.485 / 0.449 for the two rejected drafters, with misfits of 9.4 and 13.1. They differ from each other by 0.3 points on average.
- Against heuristic decks the scorers can hardly be told apart, so that check shows nothing: real 0.714 ±0.008 (13,474 pod games); free 0.718, last refit 0.707, s0 0.679.

## 4. Headroom

**Picking the best of K drafts afterwards.** I use a true spread of 6.2 points [5.2, 7.1] (the 6,000 trained decks of section 1). The final drafter's own decks
give 5.5 [2.3, 7.3] (33 decks with 240 games each, from the card-swap pilot). Against heuristic decks they win 0.72.

| Best of | Perfect selector | S (correlation 0.87) | 0.72 becomes, perfect / S |
|---|---|---|---|
| 2 | +3.5 points | +3.0 | 0.75 / 0.745 |
| 4 | +6.4 | +5.6 | 0.77 / 0.765 |
| 8 | +8.8 | +7.7 | 0.79 / 0.78 |
| 16 | +10.9 | +9.5 | 0.80 / 0.795 |

- A richer scorer adds nothing here: on the final drafter's decks its corrections were worth 0.0000 nats (section 2).
- This is hindsight. A real drafter gets each set of packs once, so these are not gains it can have. They only show the scale.

**What a better reward could still add to the draft** (rough):

| Reward | 0.72 against heuristic decks could become | Why |
|---|---|---|
| Linear S without luck (500,000+ games) | about 0.74 | the toy in section 5: 2.7 points of loss at 154,000 games |
| Perfect knowledge of deck strength | about 0.76 (0.74 to 0.78) | without luck a linear S would still miss about 2.2 points [0, 3.3] of what separates these decks, as much as the luck (2.1). So the toy's price is paid once more |

So the reward is worth fixing once, cheaply. It is not worth a research project: the whole gap between today and a perfect reward is about 4 points.

## 5. Which reward?

**What a unit of compute buys.** Decks from the same packs differ by a few points in truth, and one game is a coin flip with a standard deviation of 50 points.
So a reward's worth is the share of its variance that is true strength, per second of CPU. (A pod draft costs 0.05 s, a real game 0.4 s.)

| Reward for one draft | Biased? | Share of variance that is true strength | CPU per deck | Information per CPU second, S* = 1 |
|---|---|---|---|---|
| **S*(pool)** | yes, by the error of S | 65-75% | 0.006 s | **1** |
| One real game | no | 0.8% | 0.2 s | 1/3,000 |
| 8 real games | no | 6% | 1.6 s | 1/3,000 |
| S* + (real result − S*) | no | as real games: S* removes under 1% of a game's noise | as real games | 1/3,000 |
| Play net's value head | yes, more | about 29% | about 0.016 s | 1/6 |

(Assumes a true spread of 4.5 points among decks from the same packs: the 6.2 points of section 1 times 0.72, the share of S's own spread that is left inside a set of packs.)

**Games are worth far more inside the scorer than as a reward.** One game informs the weights of about 45 card slots, and those weights serve every later draft.
The luck in S on the final drafter's decks has a variance of about 75/G after G games (50/G among decks from the same packs), in squared win probability. I checked that formula on separate
sets of label games: predicted 1.30 points, measured 1.29 (five sets of 153,600 games). One deck's own N games leave 0.25/N.

| Evidence behind S | Luck in S on the final drafter's decks (points) | Same packs |
|---|---|---|
| s0: 818k games (but stale, section 3) | 0.7 | 0.5 |
| **Every refit from cycle 2 on: 154k games** | **2.1** | **1.7** |
| The same + the play training games of those two cycles (304k) | 1.6 | 1.3 |
| All nine cycles + all play training games (2.0M) | 0.6 | 0.5 |

S itself spreads by 5.4 points over those decks, and 3.9 among decks from the same packs. So from cycle 2 on about a fifth of the reward's variance inside
a pack was luck in the fit, half of it new every cycle, and the drafter was paid to find it.

**What that costs, in a toy draft.** 8 seats, two-colour decks, the fitted card weights as truth, luck drawn from the scorer's own error matrix. Seat 0 follows
the new scorer to the letter, the other seats the one before it (24 draws of the luck, 500 pods each).
(The error matrix alone gives 1.7 points of luck on the final drafter's real decks at 154k games, a bit less than the 2.1 above. So the toy does not exaggerate the luck.)

| Games behind each refit | Gain the scorer promises over the last drafter | Real gain | Real loss against a scorer without luck |
|---|---|---|---|
| 50k | +4.1 ±0.6 | −2.8 ±1.0 | 8.3 ±1.0 |
| **154k, as in the run** | **+1.2 ±0.2** | **−0.9 ±0.5** | **2.7 ±0.5** |
| 300k | +0.6 ±0.1 | −0.2 ±0.2 | 1.1 ±0.2 |
| 500k | +0.4 ±0.1 | −0.1 ±0.1 | 0.7 ±0.1 |
| 1M | +0.2 ±0.1 | −0.1 ±0.1 | 0.3 ±0.1 |

- This is the run's pattern: a promise after every refit, and no gain or a loss in real games. (Report 01: cycle 7 promised +2.0 points and played −2.3 ±1.5, cycle 8 promised +2.5 and played −4.1 ±1.5.)
- So the average log-loss gain is the wrong yardstick for "enough games". It is flat from 100,000 games on, but a drafter that maximises S needs about 500,000.
- The toy drafter is cruder than ours, so read the sizes as rough. Shrinking the weights towards the average card did not lower the loss (toy: 1 to 2 points worse from 154k games on).

**Two ideas to drop:**
- *Real-game residuals as a correction per draft.* Unbiased, but as noisy as real games. The same games give more through a refit.
- *Training the scorer on card swaps (idea 3 in `NEXT_BRIDGE_IDEAS.md`).* By the pilot's own paired errors, swaps need about 27 times the games for the same accuracy. The pilot found no spread of card values beyond noise.

## 6. "Before" picture: what the scorer pays for

`mtg/tools/scorer_bodies.py` on the free-label scorer (1.57M games). Run it again after the combat change.

Weights in logits per copy, average nonland card = 0. 0.043 logits = 1 point against the field. The 17Lands model is a yardstick only:
humans attack and block freely. It is rescaled to the same spread.

| Class | Cards | Ours | 17Lands | Ours − 17Lands |
|---|---|---|---|---|
| All creatures | 154 | +0.025 | −0.008 | **+0.033 [+0.023, +0.043]** |
| Noncreature spells | 87 | −0.042 | +0.014 | **−0.056 [−0.070, −0.044]** |
| Creatures, mana value 1-2 | 51 | +0.004 | −0.012 | +0.016 [−0.002, +0.031] |
| Creatures, mana value 3 | 38 | +0.051 | 0.000 | +0.051 [+0.030, +0.069] |
| Creatures, mana value 4 | 31 | +0.044 | −0.007 | +0.051 [+0.029, +0.070] |
| Creatures, mana value 5+ | 34 | +0.010 | −0.014 | +0.024 [+0.003, +0.042] |
| Toughness 4 or more | 42 | +0.020 | −0.013 | +0.033 [+0.014, +0.047] |
| Big bodies, 4/4 or more | 23 | +0.021 | −0.004 | +0.025 [−0.007, +0.054] |
| Flying, at equal mana value, power and toughness | 34 | −0.021 | +0.037 | **−0.058 [−0.082, −0.033]** |
| One more toughness, same terms | 153 | −0.004 | −0.002 | −0.002 [−0.012, +0.010] |

Whole decks, real games (30,000 decks). Points per card, against a noncreature spell in the same slot:

| Mana value 1-2 | 3 | 4 | 5+ | Extra if toughness 4+ | Extra if flying |
|---|---|---|---|---|---|
| +2.16 ±0.06 | +3.19 ±0.06 | +3.04 ±0.08 | +1.73 ±0.10 | −0.97 ±0.08 | −0.65 ±0.05 |

- **Creature count is what wins.** Decks in the lowest fifth by creatures win 39.7%, in the highest 57.0%.
- **The clear gaps to human games are creatures over spells, and flying.** Both fit the combat limits: when one block is the most a defender can make, evasion buys little and every extra attacker counts.
- **"Cheap bodies are overrated" is not what the weights show.** The gap is largest at 3 and 4 mana, not at 1-2.
- **"High toughness is underrated" is half supported.** Whole decks lose about a point per such card, but the card weights show no gap to 17Lands.
- These are associations. Weak use of removal and tricks by our net would also favour creatures. If the gaps shrink once full combat is in, combat was the cause.

## 7. What a new set costs

How much of S can be guessed for a card nobody has played? I predicted each card's weight from the card table, with that card left out (244 cards, 10 folds),
and scored decks with guesses only. Test: 62,458 games between held-out decks.

| Scorer | Gain | AUC |
|---|---|---|
| Fitted on 1.0M games | 0.0471 ±0.0023 | 0.671 |
| **Guessed, every card unseen, no games** | **0.0281 ±0.0018** | 0.633 |
| Guessed from stats only (mana value, power, toughness, type, keywords, colours) | 0.0280 ±0.0018 | 0.633 |
| Creature or not, nothing else | 0.0167 ±0.0014 | 0.602 |

| Games in the new set | 1,000 | 3,000 | 10,000 | 30,000 | 100,000 |
|---|---|---|---|---|---|
| Today's fit | 0.0166 | 0.0259 | 0.0370 | 0.0422 | 0.0460 |
| Cards shrunk to the average card | 0.0262 | 0.0319 | 0.0380 | 0.0427 | 0.0460 |
| Started from the guess | 0.0281 | 0.0328 | 0.0387 | 0.0431 | 0.0461 |

- The guess explains only 31% [21, 39] of the differences between cards, but 60% of the gain on whole decks. Rules text adds nothing to the stats.
- **30,000 games give about 90% of the scorer, 100,000 give 98%.** At 39 games a second that is 13 and 43 minutes. The guess saves games only below about 30,000.
- Caution: the left-out cards come from the same set, and "creatures are good" is part of what is guessed. Both may change with a real new set, or with full combat.

## 8. What looked wrong

1. **Every label, gate and card-swap game was played twice.** The arena seats each deal both ways with the same net on both sides, so the second game is a copy: 115,199 of 115,200 label deals, 48,000 of 48,000 deals of the card-swap pilot.
   - Cost: 56 of the 250 minutes of a cycle (22%).
   - Sampling moves instead of taking the best one does **not** fix it. In a test with sampled moves 33 of 40 deals still ended the same, because both seatings draw the same random numbers.
   - The fix landed tonight (`arena --once`, used by `scorer_gen.py`, `draft_eval.py` and `ablate.py`; not committed yet). It needs a rebuilt `mtg-play` on the PC.
   - The gate still throws away half of what is left, because it pairs two decks of the same drafter half of the time. 16,000 distinct and mixed games would give ±0.8 points instead of ±1.5.
2. **The pilot's error bars are too narrow.** `ablate.json` counts both copies: its unpaired standard error is 0.108, not 0.077. Its docstring also says "final drafter's decks", but it drew from the mixed label file.
3. **Human data shapes the draft reward.** Every fitted scorer copies the allowed deck shapes (16-17 lands, 10-19 creatures, 6-15 cheap spells) from the 17Lands model, at 0.1 logit per card outside them. My `scorer_free.py` copies the same limits by default. On the final drafter's decks the land limits always bind, the creature maximum on 22% of decks.
4. **The last refit knew nothing about lands and used it.** 99.1% of its label decks had 17 lands, 0.1% had 16. It still built 38% of the final drafter's decks with 16. The free games hold every land count. By them the 17th land is worth +3.0 ±0.6 points when it replaces the weakest spell, and an 18th another +2.7 ±0.8. The card-swap pilot, which is randomised, supports the 18th only weakly: +1.1 ±1.1 (weakest of five spells). Arms B and D test it.
5. **The play layer never saw a new deck** (also report 01). Its settings pointed at a file the driver did not write. I matched 100,000 of its games to the old deck file. `scorer_free.py` stops when that happens.
6. **The refits were checked only against heuristic decks** (`predicted_gap`). That is the one comparison where every scorer looks good, so nothing showed the chase.

Minutes per cycle (mean of cycles 2-8):

| Play training | Label games | Draft training | Gate | Play check | Total |
|---|---|---|---|---|---|
| 76.8 | 82.1 | 61.6 | 28.9 | 0.9 | 250.4 |

Without label games and gate copies a cycle takes 154 minutes. With a draft pass of 150 iterations instead of 400 it takes 115.

## 9. What I did not check

- **No drafter was trained on the free-label scorer.** That is the test below.
- Label games of cycles 2-8 are not on this Mac. I had the fitted scorers and the counts, not the games.
- Why the pre-run label games are worse. The player, best-move play, or the decks (87% had 16 lands, later label decks 99% 17) could each be the reason.
- The richer scorers learned only from the play run's old decks. A net trained on many games between new decks was not tried.
- Whether the scorer's builder finds the best deck of a pool (report 01, section 7).
- Everything here comes from the game with limited combat options.

## 10. What this means for the next run

**Keep S*(pool) as the only draft reward, and keep the linear form. Change what it learns from.**

1. **No label games.** Fit S on the play layer's own training games with `scorer_free.py`, the last scorer as `--prior`, weight `auto`. The fit takes about 2 CPU minutes, so it can follow play as closely as wanted.
2. **At least 300,000 games behind any scorer a drafter trains on, better 500,000.** That is about 400 to 600 play iterations (800 usable games each). The run used 154,000 per refit.
3. **Let play see the drafted decks,** about half drafted and half ordinary. A game between ordinary decks teaches the scorer 1.75 to 2 times as much per game, also about drafted decks. The drafted half covers the cards that matter now. Check the deck file on every start.
4. **One draft pass of about 150 iterations per new scorer,** always from the accepted drafter.
5. **Judge every draft pass with a second scorer that shares no games with the reward:** `scorer_free.py --half 0` for the reward, `--half 1` for the judge, then `scorer_judge.py --new NET --old NET` (45 seconds). In this run such a judge would have called both rejections.
6. **Real games only at the final gate:** against the accepted drafter, all games distinct and mixed (16,000 give ±0.8 points). On a rejection go back to the accepted weights. Do not believe a promised gain under 3 points.
7. **After full combat start the evidence from zero.** No draft pass before about 300,000 new games. The old scorer may enter only as an `auto` prior. Then compare `scorer_bodies.py` with section 6.

**As play improves, change the evidence, not the kind of reward.** Decks did not matter more with better play, and the start net's scorer kept 92-95% of its value (report 01). Refit after a gain of about 50 Elo, or
at once when the rules or the options change. A richer scorer is worth another look only if `scorer_models.py` shows the linear one missing more than 10% of the variance (5.5% now).

**Drop:** richer nets for S, matchup terms, stronger shrinkage, S as an input of the play critic, real games as a per-draft reward, card-swap training.

**The pre-set test** (about an hour on the PC, no new label games):

- Two draft passes of 150 iterations, both from the accepted drafter i03080: **F** on `lab/bridge2-scorer/s-free-half0.json` (786,000 free games, no label games at all), **L** on the last refit `bridge/s-c09.json` (the Mac's copy is `s-current.json`).
- Before any game, write down what the judge says (`s-free-half1.json`, no games shared with F's reward). This also tests the judge.
- 30,000 distinct games in a round robin between the decks of F, L and i03080, every game between two arms (±0.8 points per comparison).

| Result | Meaning |
|---|---|
| F beats i03080 by 0.8 points or more | **Confirmed.** Luck in the scorer was the brake. The toy predicts about +2. Use F, keep 500,000 games behind every scorer |
| F within 0.8 of i03080 and not below L | Label games are not needed, but the reward is no longer the limit either. Freeze the draft and spend the time on play |
| F loses to i03080 by 0.8 or more, or to L by 1 or more | **Killed.** The free games misjudge drafted decks. Buy labels on the newest decks, 300,000 or more per refit |

Commands for F, from the repository root (not run yet; for L change the name and `MTG_DECK_MODEL`):

```
D=$PWD/mtg/data.nosync; L=$D/lab/bridge2-scorer
MTG_FORMAT=set:FDN MTG_DECK_MODEL=$L/s-free-half0.json MTG_HUMAN_POOLS=$D/human/fdn-pools.jsonl MTG_HUMAN_DECKS=$D/human/fdn-decks.jsonl \
  python3.12 selfplay/tools/trainctl.py new draft-F -- --bin $D/runs/bridge-draft/bin/mtg-draft --players 8 --games 1000 --iters 150 \
  --init $D/runs/bridge-draft/nets/i03080.safetensors --warmup 10 --seed 3
python3.12 mtg/tools/scorer_judge.py --new $(ls $D/runs/draft-F/nets/i*.safetensors | tail -1) --old $D/runs/bridge-draft/nets/i03080.safetensors \
  --decks $L/F-vs-i03080.jsonl --scorer $L/s-free-half1.json --build $L/s-free-half0.json
```

## Files

Tools (in `mtg/tools/`, not committed): `scorer_free.py` (scorer from a play run's logs), `scorer_judge.py` (judges a drafter without games), `scorer_models.py` (ceiling and richer scorers), `scorer_bodies.py` (the "before" picture), `scorer_data.py` (label batches to one table).
Data (in `mtg/data.nosync/lab/bridge2-scorer/`): `s-free.json` and `s-pooled.json` (scorers the draft can load), `s-free-half0.json` and `s-free-half1.json` (separate halves: one for the reward, one for the judge), `chase/` (the drafts behind the gate table), `bodies-before.json`, `games-bridge-play.npz` (all 1.97M games of the play run as deck pairs), `labels.npz`, `deep/` (the four-arm test).
