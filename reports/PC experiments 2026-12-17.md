# PC experiments, 2026-12-17 (in progress)

What the PC is testing today, so the Mac can pick other things. Results will be added here when the runs finish.

## Done so far

**Critic flags (`fdn-play-critic-t1`, seed 1, 60 iterations, flags `--value-window 20 --value-holdout 0.1 --adv-fallback 0`) vs `fdn-play-night1` (no flags, first 60 iterations):**
- `critic_ev` goes from −0.12…−0.18 to about 0.00, but `critic_ev_hold` stays at −0.03…+0.02. The critic still doesn't generalise.
- `adv_fallback` is on in 90–100% of iterations 1–20 and 40–50% of later ones.
- Strength: no gain.
  - Head-to-head at i00060: 50.1% ± 2.5 over 1,000 games.
  - Vs the heuristic bot at iterations 10–60: an average of 0.49 against the control's 0.54, from 400-game evals at ±4.4.
- Entropy stays higher: 0.63 against 0.37 at iterations 51–60.

**Draft deck model A/B (`fdn-draft-ab-old` = v1 deck model, `fdn-draft-ab-shape` = shape/support deck model; same init, seed 1, 60 iterations):**

| | old model | new model |
|---|---|---|
| reward decks inside the support (humans: 93%) | 82% | 99% |
| drafts that aren't two colours | 4–11% | 1–3% |
| held-out human-pick top-1 at iteration 50 (66% at the start) | 49.1% | 50.6% |

- Both arms beat the pretrained net (`i00000`) under the deck-model reward.
  - Margin at `i00050`: +0.06 to +0.07, ±0.004.
  - Win rate: 58–63% over 800 drafts.
- So RL does climb the reward while moving away from humans: the reward disagrees with humans somewhere.
- Cards RL moved earlier and later vs the pretrained net: correlation of the ATA change with 17Lands GIH WR is −0.15, a slight move toward better cards.
  - Some moves are clearly wrong: Skyknight Squire 9.8 → 17 (GIH 0.589), Secluded Courtyard 25.7 → 18 (GIH 0.468).
  - Creatures tend to drift later, and non-creature spells earlier.

## Running now (PC)

**Play, three arms.** All use seed 2, 5 threads each, started together, 60 iterations, flags from critic-t1:

| run | change |
|---|---|
| `fdn-ab2-base` | none (`--adv-fallback 0`); the seed-noise reference against critic-t1 |
| `fdn-ab2-reinforce` | `--adv-fallback 1`: critic never used in advantages (plain outcome) |
| `fdn-ab2-detach` | `--value-detach` (new, `a8e70bf`): value heads don't train the trunk |

Scored afterwards with 2,000-game arena evals vs the heuristic bot and a round robin of the `i00060` nets.

**Draft, real games.** `mtg/tools/draft_real_games.py` checks whether RL-drafted decks win more real games:
- Basics are added to the drafted decks, and RL decks are interleaved with pretrained ones in a decks file.
- `fdn-play-night1` `i00130` plays both sides.
- It counts the RL decks' win rate in mixed pairings, about 3,000 games per arm.
- A 50-deal trial worked: 0 deck-mapping errors.

## Not being tried on the PC (free for the Mac)

- A separate small critic trunk; dropout on the sparse deck inputs for the value heads only; tanh-bounded value outputs.
- Auxiliary targets for play (life difference, turns left): needs Rust `aux_names`.
- Draft: a KL or behaviour-cloning anchor to the human-pick pretrained net; lower draft lr; a human-pick loss mixed into the draft update.
- Play: `--gae 1.0` with the critic; fewer value epochs (critic only, 1 epoch).

## Tools

- `mtg/tools/draft_ab.py OUT.json RUN...`
  - Per analysed iteration: human-pick top-1, Spearman of pick order vs 17Lands ATA, and colour mix vs 17Lands.
  - Shape of the reward builder's decks vs human decks and the deck model's support.
- `mtg/tools/draft_real_games.py DRAFT_RUN NET_ITER PLAY_NET OUT_DIR [deals]`: the real-games deck test above.
