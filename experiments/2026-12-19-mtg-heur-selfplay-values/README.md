---
id: 2026-12-19-mtg-heur-selfplay-values
title: Card values from FDN self-play (heuristic, play net, phase) and text-only evaluators vs 17Lands
area: mtg
kind: analysis
status: done
started: 2026-12-19 00:14
ended: 2026-12-19 02:34
machine: mac
asked_by: user
recorded: reconstructed (mtg/HEURISTIC_REPORT.md, run folders, transcript 4a81ad7f; see Sources)
related: [2026-12-18-mtg-phase-ai-fair-play, 2026-12-19-mtg-heur-drafting-arms, 2026-12-19-mtg-heur-dsk-ktk-loso]
---

## Question
Can card values measured only from our own games, with no human data, rank cards the way humans do? Does a stronger self-play player give more human-like values? Can a text-only evaluator get there?

The user asked to "think about ways to tune the draft and play heuristics better". The "no manual pull toward human data" rule applies, so 17Lands is used only as a yardstick. The answer decided where the new heuristic's card values come from.

## Setup
- Code:
  - commit 9941d19:
    - `mtg/tools/selfplay_gih.py`: per-card games-in-hand win rate and improvement-when-drawn (iwd) from room records;
    - `text_value.py`: rules2 hand-written text rules and the text→self-play model;
    - `l17_gih.py`: the 17Lands yardstick;
    - `lab_job.py`;
  - commit ba7b45a: human pick order (ATA) as a second yardstick;
  - commit 558b156: rules2 re-weighted by self-play, FDN cross-validation.
- trainctl job `heur-lab-sp` = `lab_job.py mtg/data.nosync/heur-lab/sp-steps.json` (`code/sp-steps.json`), binary `heur-lab/bin/mtg`. Steps:

  | Step | Agents | Rooms | Seed | Games |
  |---|---|---|---|---|
  | sp-heur | `heuristic*8` | 8,000 | 1001 | 95,943 |
  | sp-net | `net:play=bridge/nets/play-accepted-c01*8` | 6,000 | 1001 | 71,924 |
  | sp-phase | `phase:hard:play=1:hdraft*8` (fair) | 1,500 | 1001 | about 18,000 |
  | sp-phasedecks | `phase:hard:play=1*8` (phase drafts too) | 1,000 | 2002 | — |

- The analysis steps (`gih-*`, `text-report`) ran inside job `heur-lab-r2` (`code/r2-steps.json`, first 5 steps).
- Output: `mtg/data.nosync/heur-lab/sp/*.gih.json`, `scores/`, and `text-report.json` (copied to `results/`).
- Yardsticks: 17Lands GIH WR and ATA for FDN, 277 cards. They are measurement only.
- Phase's AI is an arm here as a self-play player and as an evaluator.

## Decision rule
None set before. The human bar (ATA vs GIH, 0.71) and the text rules (frozen before measuring) were the reference points.

## Results
Spearman ρ with 17Lands GIH WR over FDN's 277 cards; bootstrap 95% CI about ±0.10.

| Evaluator | vs GIH | vs human picks (ATA) |
|---|---|---|
| Human pick order (ATA), the bar | 0.71 | — |
| Bridge deck scorer S (our games; pick-net drafts partly human-pretrained) | 0.52 | 0.40 |
| Self-play, phase fair, improvement-when-drawn | **0.53** | 0.51 |
| Self-play, play net, improvement-when-drawn | 0.54 (0.44–0.63) | 0.40 |
| Self-play, play net + phase rank mean | **0.56** | 0.48 |
| Self-play, heuristic | 0.23 (GIH-WR form 0.17) | 0.26 |
| Phase's card evaluator | 0.37 | 0.42 |
| Our `card_value` | 0.31 | 0.49 |
| rules2 (text, hand-written, frozen) | 0.35 | 0.28 |
| Text model fitted to self-play (10-fold CV) | 0.19–0.25 | about 0.3 |
| rules2 re-weighted by self-play | 0.15–0.30 | — |
| is-creature / mana value | 0.14 / 0.07 | — |

- Reliability: two halves of the heuristic games agree at 0.98. The play net and phase agree with each other at 0.74.
- Underrated by self-play: Chandra, Kaito, Vivien Reid, Burst Lightning, Day of Judgment, Valkyrie's Call.
- Overrated: Shivan Dragon, Juggernaut, Grappling Kraken, Quilled Greatwurm.

## Verdict
- Card values from strong self-play reach about three-quarters of the human bar (0.53–0.56 vs 0.71) with no human data.
- The ceiling is the player: heuristic 0.23 → net 0.54 / phase 0.53.
- Text-only evaluators stall at 0.2–0.37. Fitting text to self-play didn't beat the frozen hand rules.
- Confound: the bridge play net was trained on human-drafted decks.

## Next
- 2026-12-19-mtg-heur-drafting-arms asks whether these values win games.
- 2026-12-19-mtg-heur-dsk-ktk-loso asks whether they generalise to other sets.
- Report recommendation: values come from the pilot's own self-play; text is only a prior for new sets.
- Don't do more text feature engineering without a new reason.

## Sources
- `mtg/HEURISTIC_REPORT.md` (44a6f44), the "Yardsticks" table.
- Run folders `mtg/data.nosync/runs/heur-lab-sp`, `mtg/data.nosync/heur-lab/sp/`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-19 05:14–07:36 UTC. Assistant progress messages give the game counts and ρ values.
- Game counts for sp-heur and sp-net are certain (from `sp-*.gih.json` `games`, as quoted in the transcript). The sp-phase count is approximate.
- High confidence.
