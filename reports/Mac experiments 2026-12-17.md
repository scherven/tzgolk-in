# Mac experiments, 2026-12-17

These complement the PC's list (`reports/PC experiments 2026-12-17.md`). Headline: **a small critic that reads only the dense features fixes the critic and makes the play net much stronger** (`ppo --critic-dense 64 --value-detach`, commit 72a8203). Draft: a lower learning rate or a higher entropy bonus doesn't change how far RL drifts from human picks. The drift comes from the reward.

## 1. Critic study, offline (`mtg/tools/critic_study.py`)

**Setup.**
- 4,000 games played by `fdn-play-night1` i00136 for fitting, and 1,000 more games held out.
- Each critic design trains on the value losses only, the way ppo does: lr 3e-4, minibatch 4096, 6 epochs.
- The score is explained variance of the outcome margin (ppo's critic_ev).
- Results: `mtg/data.nosync/critic-study/results.json`.

| design | best held-out score | held-out score at epoch 6 | score on training games at epoch 6 |
|---|---|---|---|
| night1's critic, untrained further | −0.08 | | |
| life-total baseline (least squares) | 0.16 | | |
| full net trains (ppo today), 4k games | 0.02 | −0.09 | 0.995 |
| full net, without the deck-list ids (slots 11 and 12) | 0.14 | −0.05 | 0.97 |
| full net, 30% card-id dropout (1k games) | 0.23 | −0.01 | 0.99 |
| fresh small net, with card ids | 0.20 | −0.14 | 0.98 |
| trunk at lr 1e-5 / 3e-6, heads at 3e-4 | 0.28 / 0.29 | 0.19 / 0.23 | 0.81 / 0.69 |
| trunk frozen, heads only (`--value-detach`) | 0.28 | 0.21 | 0.61 |
| **small net, dense obs + dense hidden only, no card ids** | **0.35** | **0.35** | 0.44 |
| the same at 1k games (one iteration) | 0.32 | 0.31 | 0.44 |
| dense only, width 64 and 1 block / width 256 and 4 blocks | 0.35 / 0.34 | 0.35 / 0.26 | 0.44 / 0.58 |

**Why it memorises.**
- Each game gives about 135 similar records that share one outcome. So a ppo iteration has only about 1,000 real labels.
- The bag of card ids lets a net tell games apart. Any critic that can learn from those ids memorises within 1–2 epochs, even without the deck list.
- No dense feature is fixed within a game, so the fingerprint is the card-id bag, not one input.
- A critic that sees only the dense features generalises and stays stable however long it trains.

## 2. Play: `mac-play-dense`

**Flags:** seed 2, the PC's ab2 settings (`--value-window 20 --value-holdout 0.1 --adv-fallback 0`) plus `--value-detach --critic-dense 64`. It ran 60 iterations, then was extended to 120.

**The critic in the run:**
- critic_ev 0.25 at iteration 5, 0.38 by iteration 30, and 0.37–0.40 from there to 120.
- Fit ≈ held-out throughout (e.g. 0.42 / 0.38 at iteration 120).
- The fallback never triggered.
- For comparison, critic_ev was −0.13 on average in the night run and about 0 in critic-t1.

**Strength, Mac arenas (2,000 games each, ±1.7):**

| a | b | a's win rate |
|---|---|---|
| dense i00060 | heuristic | 66.1% |
| dense i00060 | critic-t1 i00060 | 61.3% |
| dense i00060 | night1 i00135 | 63.1% |
| dense i00120 | heuristic | 68.5% |
| dense i00120 | dense i00060 | 54.2% |

**PC round robin of the i00060 nets** (PC binaries, seed 8, a's win rate):
- dense vs detach 0.544, vs critic-t1 0.618, vs night1 0.616, vs base 0.639, vs reinforce 0.736.
- Vs the heuristic: dense 0.664, detach 0.624, night1 0.557, critic-t1 0.536, base 0.529, reinforce 0.405.

What that means:
1. Stopping value gradients from reaching the trunk (`--value-detach`) gives most of the gain.
2. The dense critic adds about 9 points head-to-head on top of detach.
3. The window and fallback flags alone give nothing.
4. Plain outcome advantages (reinforce) are clearly worse, so a good critic matters.

After iteration 60 the gains slow down: 60 → 120 is +4 points head-to-head and +2.4 vs the heuristic. In-run evals were about 0.70–0.73 vs the heuristic from iteration 60 on.

## 3. Draft arms

**Setup:** seed 1, init fdn-pick, the PC's ab-shape settings (new deck model), 60 iterations.

| run | human-pick top-1 at i00050 (start 0.662) | ATA ρ at i00050 (start 0.832) | reward margin vs i00000 (800 drafts) | not two colours | final entropy |
|---|---|---|---|---|---|
| fdn-draft-ab-shape (PC, control) | 0.506 | | +0.064 | 1–3% | 0.51 |
| mac-draft-ctl | 0.514 | 0.699 | +0.059 | 2.9% | 0.53 |
| mac-draft-lr1e4 | 0.519 | 0.701 | +0.059 | 1.6% | 0.43 |
| mac-draft-ent03 | 0.485 | 0.678 | +0.062 | 0.5% | 0.75 |

- The Mac control reproduces the PC run, so seed and hardware noise is small.
- A 3× lower lr gives the same reward gain and the same drift by iteration 50.
- A 3× entropy bonus drifts further.
- So step size and exploration don't explain the drift. The reward pulls away from human picks.

The PC found that RL-drafted decks lose real games: 44.3% ± 1.8 for ab-shape i00050. Real-games results for the Mac arms (`mtg/tools/draft_real_games.py`, night1 i00130 plays both sides, 6,000 deals):

| RL net | RL decks' win rate vs pretrained-drafter decks (about 5,980 mixed games each, ±1.3) |
|---|---|
| mac-draft-ctl i00010 | 46.9% |
| mac-draft-ctl i00050 | 42.9% |
| mac-draft-lr1e4 i00050 | 45.3% |
| mac-draft-ent03 i00050 | 43.9% |
| fdn-draft-ab-shape i00050 (PC) | 44.3% ± 1.8 |

- RL drafting makes the decks worse in real games from the first iterations, and they get worse the longer it trains.
- The lower lr loses a little less (+2.4 points vs the control, roughly 1.3 standard errors). It moves more slowly, but in the same direction.
- 0 colour-mapping mismatches here, because the Mac collected decks and played them with the same binary.
- The caveat from the PC still applies: the judge (night1 i00130) learned on human decks.

## Suggested next steps

1. Make `--value-detach --critic-dense 64` the default for play runs. The PC is checking it at seed 3 and with λ 0.8 (`fdn-ab3-*`).
2. Play-net gains flatten after about 60 iterations. The next levers there are the opponent pool and league, more games per iteration, or aux targets.
3. Draft: the deck-model reward is over-optimised. Score draft changes on real games, not on the reward. Options, for the user to choose:
   - Refit the deck model on our own play-net games (REWARDS.md §3).
   - Use the real-games win rate as the reward, at least to check against.
   - Early-stop on real games.
