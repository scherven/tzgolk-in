# Why play PPO stopped improving: signal and noise

2026-12-21, draft of 20:50. Parts marked PENDING wait for the shared lanes. Intervals are 95%. "Points" are percentage points of win rate. c08 is the final play net (iteration 1960).

## Answer so far

- **The hypothesis holds: at the plateau an update is almost all noise.** 4% of a 1,000-game gradient is signal, and 9% of what an update does to the policy.
- **The clearest number:** by its own 1,000 games an update gains +38 points. On other games it gains -0.2 +-0.2.
- **But the noise did not grow.** It was the same at iteration 0. The pull shrank as the net got closer to where it was going.
- **And the noise is not harmless wandering.** What all updates have in common is a push toward more random play, against the win-rate gradient.
- **Much of the signal that is left says "be less random".** The deployed player takes its top move, so it already has that for free. (Two chunks of 20 so far.)

## 1. Rules set before the runs

Written at 19:08, after a first look at 2,000 games of c08 (critical batch about 20,000 games) and before everything else. Later rules carry their time.

| Question | What would change the decision | Verdict |
|---|---|---|
| 1. Is a 1,000-game gradient at c08 mostly noise? | The hypothesis is wrong if half or more of it is signal (critical batch under 1,000 games, in Adam's units) | **Holds.** Critical batch 23,100 games |
| 2. Was it always like this? | If the critical batch at i00000 and i00400 is within 2x of c08's, the noise was the same while the run improved, and noise alone does not explain the stop | PENDING. The run's own path says the noise was the same (section 3) |
| 2b. Did the run still climb under its noise? | Average of i1520-i1960 against average of i1060-i1500, 3,000 deals. Above 50% by more than the interval: it was still climbing, so calmer updates should keep climbing. Inside the interval: the centre stood still, and calmer updates only win back what the noise costs. (The main session ran it as i1510-1950 against i1060-1500, 2,000 deals) | **Stood still:** 0.507 +-0.010 |
| 2c. Is there signal left at the centre? | Gradient at the averaged net. If its signal is under a quarter of c08's, most of c08's signal is the pull back to the centre | PENDING |
| 3. Is a better critic worth it? | It goes into the next run if it lowers the critical batch at lambda 0.95 or 1.0 (where a biased critic can't fake signal) by 1.5x or more, with the interval clear of 1. (Changed at 19:42, before any critic was fitted: the signal at lambda 1 is too small for that comparison. I use the real gain per step of equal noise, judged by lambda 1. Games needed fall with its square, so 1.22x means 1.5x fewer games) | PENDING |
| 4. Can data on disk give a better net? | One net made from the 20,000 games has to beat c08 over 1,500 paired deals with the 95% interval above 50%, then again on 3,000 fresh deals. It says more than averaging does only if it also beats avg-1060-1960 | PENDING |
| 5. Is the signal only "be less random"? (20:21, before its arenas) | c08 + 0.1 x the averaged gradient step of all 20,000 games. Predicted: about +2 points when both players sample their moves, 0 to +0.5 when both take their top move. A clear top-move win means I am wrong | PENDING |

## 2. Signal and noise at c08

Data: 20,000 self-play games of c08, 400 groups of 50. The loss, GAE, critic and net are the trainer's own code. Signal is measured by products between disjoint groups, so noise adds no bias.

**Checks passed**
- Recomputed log-probabilities match the recorded ones (largest difference 2.3e-4, 161,798 decisions).
- With random signs on the advantages the signal is zero (z = -1.2 and 0.7, 10,000 games).
- My copy of an update matches the run's log (KL 0.019-0.022, clipped 8%, policy loss -0.0135).
- The compressed gradients agree with the full 5.0M-number vectors.

### The gradient

| Lambda | Critical batch, games | Signal in 1,000 games | Cosine of two 10,000-game gradients |
|---|---|---|---|
| **0.8 (the run)** | **23,100** (20,500 to 26,400) | **4.2%** (at most 4.7%) | 0.30 |
| 0.8 with the entropy bonus | 28,400 (24,900 to 33,000) | 3.4% | 0.26 |
| 0.0 | 4,400 (4,200 to 4,600) | 18.5% | 0.69 |
| 0.5 | 8,300 (7,800 to 9,000) | 10.7% | 0.55 |
| 0.95 | 81,900 (66,300 to 107,000) | 1.2% | 0.11 |
| 1.0 (unbiased) | 292,000 (189,000 to 643,000) | 0.34% (at most 0.53%) | 0.03 |

- These are Adam's units: each weight's gradient divided by its usual size. That is the space the trainer moves in.
- The cosine of two independent 1,000-game gradients is the signal share: 0.04.
- **In raw units it looks far better:** critical batch 970 games (810 to 1,230), half of a 1,000-game gradient is signal, cosine 0.91 at 10,000 games. A few numbers dominate there, mostly the bias of the card table. Adam evens all weights out and loses that advantage.

### How much of the signal is real?

A lambda below 1 trusts the critic, so part of its signal can be the critic's mistakes. Lambda 1 is unbiased, so it can judge the others.

| Step along the true gradient of | Real share of its signal | Real gain per step, against lambda 0.8 |
|---|---|---|
| lambda 0.0 | 0.30 +-0.12 | 1.89 +-0.20 |
| lambda 0.5 | 0.44 +-0.17 | 1.51 +-0.11 |
| **lambda 0.8** | **0.65 +-0.20** | 1 |
| lambda 0.95 | 0.86 +-0.17 | 0.50 +-0.07 |
| lambda 1.0 | 1 | 0.25 +-0.09 |

- Two thirds of the run's signal is real.
- A lower lambda gains more per step at the same noise, but it also settles in a more wrong place.

### What one real update does

20 updates from c08, each on its own 1,000 games, with the run's settings (3 passes, 3e-4).

| | On its own games | On other games |
|---|---|---|
| Gain, judged by lambda 0.8 | **+38.4 +-1.1** | **-0.21 +-0.16** |
| Gain, judged by lambda 1 | +61.6 +-2.0 | -0.36 +-0.29 |

- An update memorises its batch.
- 8.9% (8.0 to 9.8%) of its change of the policy is signal. Signal and noise would be equal at 10,300 games.
- Its noise is 0.0108 KL: trunk 0.0046, action head 0.0013, card table 0.0012, per-card weights 0.0011, input layer 0.0003. The rest is cross terms. So freezing the per-card weights would not help much.

**What the updates have in common** (the mean of 16, tried on other games, lambda 0.8):

| Mean update x | KL | Entropy | Gain, sampling player | Same KL, c08 only made less random | Gain, top-move player |
|---|---|---|---|---|---|
| 1 | 0.001 | +0.006 | -0.05 +-0.05 | +0.67 +-0.04 | +0.33 +-0.23 |
| 3 | 0.009 | +0.017 | -0.33 +-0.18 | +1.69 +-0.08 | +0.46 +-0.34 |
| 6 | 0.032 | +0.034 | -1.09 +-0.54 | +2.70 +-0.12 | +0.26 +-0.62 |

- The common part moves toward more random play, although less random play would win more.
- Following the plain gradient of the same games, in one small averaged step, does the opposite: +2.2 points at KL 0.03 for the sampling player, about 0 (+0.2 +-1.9) for the top-move player. Two chunks only; the full check is PENDING.

**A flaw in the data.** sp-c08 was played with the final drafter's decks. The play run never saw those. So part of c08's signal here may be "learn the new decks". The same measurements on the run's own decks are PENDING.

## 3. Was it always like this?

The run's 197 saved nets, compared as policies on the same 16,384 decisions.

| Iterations | KL of a 10-iteration step | Pull back between neighbouring steps |
|---|---|---|
| 0-50 | 0.106 | -25% +-4 |
| 200-400 | 0.104 | -26% +-2 |
| 600-800 | 0.093 | -24% +-1 |
| 1,000-1,200 | 0.088 | -24% +-1 |
| 1,800-1,960 | 0.083 | -25% +-1 |

- **The noise was the same from the first window to the last.** Steps were never mostly progress, not even while the run gained 16 Elo an hour.
- What changed is the distance left. Share of the way from the start net to the late centre (average of i1500-1960): 47% at i100, 59% at i200, 73% at i400, 80% at i600, 84% at i1,000.
- **It is a cloud, not a free random walk.** The KL between plateau nets levels off: 0.09 at 10 iterations, 0.26 at 50, 0.34 at 100, 0.57 at 900. A free walk with these steps would reach 10.
- The centre of the cloud hardly moves: 0.507 +-0.010 for the later window. The forensics report's curve from training games gives +2.7 points (+0.5 to +4.9) over iterations 1,000-1,965. Both fit a climb of about one point per 400,000 games.

PENDING: the gradient at i00000, i00400 and i01000 on their own games.

## 4. Where the noise comes from

Share of the advantage's variance, c08 with the run's critic (161,798 decisions). In brackets: lambda 1.

| Between one decision and the next | Lambda 0.8 (1.0) |
|---|---|
| Only my own move resolved (59% of decisions) | 33% (31%) |
| The opponent drew | 22% (20%) |
| Both drew | 22% (19%) |
| The game ended | 9% (19%) |
| I drew | 9% (8%) |
| The opponent acted, no draw | 5% (4%) |

- Variance of the advantage: 0.16 at lambda 0, 0.18 at 0.5, 0.30 at 0.8, 0.81 at 0.95, 2.43 at 1.
- **The largest single source is the critic itself.** When only my own move resolves, little has really changed, yet the critic's value jumps.
- About half is card luck.
- The run's critic explains 39% of the result over all decisions, 2% at a seat's first decision, 7% on turns 1-4, 59% after turn 12. In our arenas the deal alone decides 56-61% of the result, so there is much left to know early.

PENDING: the better critic and the critic that sees the coming draws.

### Is a critic that sees hidden cards still unbiased?

- **Lambda 1: yes, always.** Anything fixed before the action is drawn (both hands, both libraries in order) cancels out on average, however wrong the critic is.
- **Lambda below 1: only if the critic is right on average, given what it sees, and forgets nothing that matters.** The later values it adds do depend on the action.
- Checked by exact enumeration on 200 small random games (error as a share of the largest true gradient entry, lambda 0 / 0.8 / 1):

| Critic | Error |
|---|---|
| Sees all hidden cards, exact | 0 / 0 / 0 |
| Public information, exact | 0 / 0 / 0 |
| Forgets the hand | 0.71 / 0.14 / 0 |
| Wrong by 0.5 (standard deviation) | 0.20 / 0.04 / 0 |
| Sees a card drawn after the action | 0.71 / 0.71 / 0.71 |

- **Where it can leak:** cards that were drawn later because of the action (use the library as it stood before the action); a critic fitted on the same games it judges; and, with fitted folds, products between games of different folds. I kept all products inside a fold.

## 5. What to do, by the numbers

**Batch, passes and learning rate are one knob.** With Adam and gradients that are mostly noise, only "heat" = rate x passes / square root of the minibatch matters. It sets the cost of the noise and the speed per game alike. A toy run confirms it:

| Change | Heat | Cost of the noise | Speed per game |
|---|---|---|---|
| A third of the rate | 0.33 | 0.29 | about a third |
| One pass, not three | 0.33 | 0.29 | about a third |
| Batch and minibatch x4 | 0.50 | 0.46 | about half |
| Batch x4, same minibatch | 1.0 | 0.99 | the same |
| Weights averaged over the last half | 1.0 | 0.36 | the same |
| Half the gradient noise | 1.0 | 0.50 | higher |

Two things beat the trade: averaging, and a less noisy gradient.

PENDING: predictions against tests, and "What this means for the next run".
