# PC experiments, 2026-12-17

A/B tests of the critic and draft reward fixes, run on the PC (with results from the Mac's runs where noted). All play strength numbers are arena evals after training: 1,000 deals = 2,000 games, ±1.7–1.9 points.

## Headline

1. **Play: the critic fix that works is taking it off the shared trunk.**
   - The Mac's dense critic (`--critic-dense 64 --value-detach`) beats the heuristic bot 66.4% at iteration 60. `--value-detach` alone gets 62.4%. Last night's run got 55.7% at the same point.
   - The user's flags alone (`--value-window 20 --value-holdout 0.1 --adv-fallback 0`) make no difference: 52.9–53.6%.
   - With no critic at all (always the fallback), play gets much worse: 40.5%.
2. **Draft: RL makes the decks worse in real games.**
   - The RL drafters beat the human-imitation drafter they started from by +0.06–0.07 under the deck-model reward.
   - But their decks win only 42.7% (old deck model) and 44.3% (new deck model) of real games against that drafter's decks, ±1.8, with the same play net on both sides.
   - So the draft RL is over-optimising the deck model.

## Play

All arms run for 60 iterations with 1,000 games per iteration. Unless noted, they use the flags `--value-window 20 --value-holdout 0.1 --adv-fallback 0`.

| run | seed | change | vs heuristic at 30 | vs heuristic at 60 |
|---|---|---|---|---|
| `fdn-play-night1` | 1 | no critic flags (last night's run) | (0.531, 400 games) | 0.557 |
| `fdn-play-critic-t1` | 1 | flags only | – | 0.536 |
| `fdn-ab2-base` | 2 | flags only | 0.501 | 0.529 |
| `fdn-ab2-reinforce` | 2 | `--adv-fallback 1`: advantages never use the critic | 0.385 | **0.405** |
| `fdn-ab2-detach` | 2 | `--value-detach` | 0.561 | **0.624** |
| `mac-play-dense` (Mac) | 2 | `--value-detach --critic-dense 64` | 0.639 | **0.664** |

**Round robin of the iteration-60 nets** (win rate of the row net against the column net):

| | dense | detach | night1 | critic-t1 | base | reinforce |
|---|---|---|---|---|---|---|
| dense | | .544 | .616 | .618 | .639 | .736 |
| detach | .456 | | .562 | .593 | .619 | .700 |
| critic-t1 | .382 | .407 | .475 | | .529 | .621 |
| base | .361 | .381 | .456 | .471 | | .604 |
| reinforce | .264 | .300 | .342 | .379 | .396 | |

**Critic quality** (`critic_ev_hold` is explained variance on held-out games, averaged over each range of iterations):

| run | 1–20 | 21–40 | 41–60 | fit vs hold, 41–60 | fallback used |
|---|---|---|---|---|---|
| critic-t1 | −0.09 | −0.04 | −0.01 | 0.56 vs −0.01 | 95% → 40% of iterations |
| ab2-base | −0.08 | −0.01 | +0.05 | 0.56 vs 0.05 | 95% → 30% |
| ab2-detach | +0.21 | +0.26 | +0.28 | 0.28 vs 0.28 | 5% → 0% |
| mac-play-dense | about +0.25 | | about +0.38 (Mac) | fit ≈ hold | never |

- **Detaching ends the memorisation.** With `--value-detach`, fit EV equals held-out EV. The critic is useful from the first iterations, and the fallback switches off by itself.
- **The shared trunk was the problem, not just the baseline.**
  - The reinforce arm (no critic in the advantages) still trains the critic through the trunk, and it is the worst of all.
  - Detach keeps the same critic inputs but stops its gradient at the trunk, and it is the second best.
  - Memorising games through the trunk was hurting the policy's features. A useful baseline then adds more on top.
- **The fallback alone doesn't help.** Plain outcome advantages are much worse than even a bad critic (reinforce 0.405 vs base 0.529). With a noisy critic, GAE λ 0.95 still beats λ 1.
- **Seed noise is small.** ab2-base (seed 2) and critic-t1 (seed 1) differ by 0.7 points vs the heuristic, and base wins 47.1% head-to-head against critic-t1.

## Draft

The two arms (`fdn-draft-ab-old` = v1 deck model, `fdn-draft-ab-shape` = shape/support deck model) share the init (`pretrain/fdn-pick`) and use seed 1, 60 iterations.

| | old model | new model |
|---|---|---|
| reward decks inside the support (humans: 93%) | 82% | 99% |
| drafts that aren't two colours | 4–11% | 1–3% |
| held-out human-pick top-1 at iteration 50 (66% at the start) | 49.1% | 50.6% |
| pick order vs 17Lands ATA, Spearman ρ, iterations 0 → 50s | 0.85 → 0.61–0.72 | 0.85 → 0.64–0.76 |
| deck-model margin vs the pretrained drafter, `i00050`, own model | +0.062 | +0.064 |
| **real games: RL decks vs pretrained decks** | **42.7% ± 1.8** (2,920 games) | **44.3% ± 1.8** (2,891 games) |
| null test: pretrained drafter vs itself (method check) | | 50.2% ± 2.3 (1,846 games) |

The Mac's `mac-draft-ctl` (seed 1) reproduces the human-pick drop: 0.662 → 0.514 at iteration 50.

**How the real-games test works** (`mtg/tools/draft_real_games.py`):
- The RL net drafts in one seat and the pretrained net in the other seven, for 100 deals × 8 rotations. The decks are built by the arm's own deck model's builder.
- Every deck gets basics up to 40 cards, split by its spells' colours, the same way for both sides.
- The RL and pretrained decks alternate in a decks file, which the play layer deals in pairs.
- `fdn-play-night1` `i00130` plays both sides; about half the pairings are RL vs pretrained.
- Each pairing's decks are checked by colour against the replay. Games that don't match (2–3%) are left out.

**Caveat:** the play net learned on 17Lands human decks, so it may play human-like decks better. The pretrained drafter's decks are closer to human decks, so some of the gap could be the play net rather than the decks. Retesting once play nets are trained on RL-drafted decks would settle it.

**What the RL drafters change** (ATA change from `i00000` to `i00050`):
- Non-creature spells move earlier and creatures later.
- Some moves are clearly wrong: Skyknight Squire 9.8 → 17 (GIH WR 0.589), Secluded Courtyard 25.7 → 18 (GIH WR 0.468).
- The correlation between ATA change and GIH WR is only −0.15.

## Batch 3: the dense critic replicated, and λ 0.8

Both arms use the Mac's flags (`--value-detach --critic-dense 64`) at seed 3, 60 iterations, 8 threads each, started together. Same evals as above.

| run | vs heuristic | vs `mac-play-dense` i00060 | held-out critic EV, 1–20 / 21–40 / 41–60 | entropy, 41–60 |
|---|---|---|---|---|
| `fdn-ab3-dense` (λ 0.95) | **0.685** | 0.527 | +0.30 / +0.36 / +0.38 | 0.59 |
| `fdn-ab3-dense-gae08` (λ 0.8) | **0.715** | **0.579** | +0.33 / +0.38 / +0.35 | 0.43 |

Head to head, λ 0.95 vs λ 0.8: 0.455 ± 0.017, so λ 0.8 wins.

- **The dense critic replicates** on another seed and computer:
  - 0.685 vs the heuristic bot, against the Mac's 0.664.
  - It's level with the Mac's run head to head (0.527).
  - Fit EV equals held-out EV, and the fallback never triggers.
- **λ 0.8 is better now that the critic is useful.** Leaning more on the critic gives +3 points vs the heuristic and wins 54.5% head to head.
  - The policy also commits faster (entropy 0.43 against 0.59).
  - This is one seed per arm, but the seeds are matched. λ 0.7 or 0.6 might be worth a try.

**From the Mac** (`reports/Mac experiments 2026-12-17.md`):
- `mac-play-dense` reaches 68.5% vs the heuristic at i00120, and its i00120 beats its i00060 54.2%. Gains slow after iteration 60.
- Draft real-games test, about 5,980 games each, ±1.3. RL-drafted decks win:
  - control i00010: 46.9%
  - control i00050: 42.9%
  - lr 1e-4: 45.3%
  - ent 0.03: 43.9%
- RL drafting hurts from iteration 10 on; a lower lr only slows the decline.

## Suggested next steps

1. **Play:** make `--value-detach --critic-dense 64 --gae 0.8` the default for play runs and run it long.
   - Then revisit what was deferred until the critic worked: entropy, λ, aux targets.
   - Drop `--adv-fallback`: with a working critic it never triggers, and without one it hurts.
2. **Draft:** don't train the draft net against the deck model as it is.
   - Options, roughly in order of effort:
     - Stop early (the human-pick and real-game measures fall from the first iterations).
     - Anchor to the pretrained drafter (KL or a human-pick loss).
     - Score drafts by real games played with the current play net, instead of or alongside the deck model.
   - Use `draft_real_games.py` as the measure for any of these, not the deck-model reward.
3. **Tooling:** `trainctl sync-code` used to reset the branch to the peer's tip and drop local commits. It's fixed in `f25a5e6`: it now fast-forwards only.

## Tools

- `mtg/tools/draft_ab.py OUT.json RUN...`
  - Per analysed iteration: human-pick top-1, Spearman of pick order vs 17Lands ATA, and colour mix vs 17Lands.
  - Shape of the reward builder's decks vs human decks and the deck model's support.
- `mtg/tools/draft_real_games.py DRAFT_RUN NET_ITER PLAY_NET OUT_DIR [deals]`: the real-games deck test.
- `ppo.py --value-detach` (`a8e70bf`); `--critic-dense W` (Mac, `72a8203`).
