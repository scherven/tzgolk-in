---
id: 2026-12-17-mtg-draft-reward-ab
title: Draft RL against the deck model - old vs shape model, lr and entropy arms, real-games test
area: mtg
kind: test
status: done
started: 2026-12-17 10:28
ended: 2026-12-17 14:56
machine: both
asked_by: user
recorded: reconstructed (run folders, scratch script, two committed reports)
related: [2026-12-16-mtg-fdn-draft-1, 2026-12-17-mtg-deck-model-check, 2026-12-17-mtg-search-draft-17l]
---

## Question
With the fixed (shape-aware) deck model, does draft RL make better drafters, and is the drift from human picks a step-size/exploration problem or a reward problem? And do RL-drafted decks win real games?

## Setup
- Code: reward fix d1aec5e; `mtg/tools/draft_ab.py` and `mtg/tools/draft_real_games.py` (c877016, c8a0d4d). Mac arms launched by the uncommitted `code/draft_arms.sh`.
- Arms (60 iterations, 8 players, init `pretrain/fdn-pick`, seed 1; configs in `results/`):

| run | machine | change |
|---|---|---|
| `fdn-draft-ab-old` | PC | deck model v1 (`fdn-deck-model.v1.json`); the Mac mirror stops at iteration 10 |
| `fdn-draft-ab-shape` | PC | shape model v2 (control) |
| `mac-draft-ctl` | Mac | v2, reproduces the PC control |
| `mac-draft-lr1e4` | Mac | v2, lr 1e-4 |
| `mac-draft-ent03` | Mac | v2, ent 0.03 |

- Real-games test: the RL net drafts one seat, the pretrained net the other seven; 100 deals × 8 rotations (PC) or 6,000 deals (Mac); `fdn-play-night1` i00130 plays both sides; colour-mismatched pairings dropped. Mac results in `results/draft-real/`.

## Decision rule
none set.

## Results
PC (from the PC report):

| | old model | new model |
|---|---|---|
| human-pick top-1 at i50 (66% start) | 49.1% | 50.6% |
| ATA ρ 0 → 50s | 0.85 → 0.61–0.72 | 0.85 → 0.64–0.76 |
| deck-model margin vs pretrained, i50 | +0.062 | +0.064 |
| **real games: RL decks vs pretrained decks** | **42.7% ± 1.8** (2,920) | **44.3% ± 1.8** (2,891) |
| null test: pretrained vs itself | | 50.2% ± 2.3 (1,846) |

Mac:

| run | top-1 at i50 | ATA ρ | reward margin | final entropy | real-games RL win (±1.3, ~5,980 games) |
|---|---|---|---|---|---|
| ctl i10 | | | | | 46.9% |
| ctl i50 | 0.514 | 0.699 | +0.059 | 0.53 | 42.9% |
| lr1e4 i50 | 0.519 | 0.701 | +0.059 | 0.43 | 45.3% |
| ent03 i50 | 0.485 | 0.678 | +0.062 | 0.75 | 43.9% |

## Verdict
Draft RL over-optimises the deck model: reward rises +0.06 while real-game win rate falls below 50% from iteration 10 and keeps falling. Lower lr only slows the decline; higher entropy drifts further. The reward, not step size, drives the drift. Caveat: the judge net learned on human decks.

## Next
Stop training the draft net against the 17Lands-fitted model; score drafts by real games. Led to the scorer-from-our-own-games plan (`2026-12-17-mtg-scorer-data-gen`, `2026-12-17-mtg-search-draft-17l`, then the bridge run).

## Sources
- `reports/PC experiments 2026-12-17.md` (Draft), `reports/Mac experiments 2026-12-17.md` §3.
- `mtg/data.nosync/runs/{fdn-draft-ab-old,fdn-draft-ab-shape,mac-draft-*}`, `mtg/data.nosync/draft-real/`.
- `code/draft_arms.sh` from `experiments/recovered/scratch/619014157578/scratchpad/`.
- Confidence: high for numbers; the PC side's rationale is from its report only.
