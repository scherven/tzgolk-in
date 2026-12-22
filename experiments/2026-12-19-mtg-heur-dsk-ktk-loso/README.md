---
id: 2026-12-19-mtg-heur-dsk-ktk-loso
title: Self-play card values on DSK and KTK, and leave-one-set-out text models (round 3)
area: mtg
kind: analysis
status: done
started: 2026-12-19 03:57
ended: 2026-12-19 06:12
machine: mac
asked_by: user
recorded: reconstructed (mtg/HEURISTIC_REPORT.md, run folder heur-lab-r3, transcript 4a81ad7f; see Sources)
related: [2026-12-19-mtg-heur-selfplay-values, 2026-12-19-mtg-heur-drafting-arms]
---

## Question
Do self-play card values agree with humans on sets other than FDN? Does a model that reads only card text, fitted on some sets' self-play values, predict a set it has never seen played? The user's long-term aim is text-based values for new sets and cubes ("the eventual way to go will be doing something with the actual text"), and the roadmap includes a leave-one-set-out stage. This decided whether text could replace self-play for new sets.

## Setup
- Code: commits 9941d19 and ba7b45a (`selfplay_gih.py`, `text_value.py --selfplay-set ...` leave-one-set-out report).
- trainctl job `heur-lab-r3` = `lab_job.py mtg/data.nosync/heur-lab/r3-steps.json` (`code/r3-steps.json`), binary `heur-lab/bin/mtg2`, seed 4004:

  | Step | Format | Agents | Rooms |
  |---|---|---|---|
  | sp-dsk-heur | set:DSK | `heuristic*8` | 6,000 |
  | sp-ktk-heur | set:KTK | `heuristic*8` | 6,000 |
  | sp-dsk-phase | set:DSK | `phase:hard:play=1:hdraft*8` | 900 |
  | sp-ktk-phase | set:KTK | `phase:hard:play=1:hdraft*8` | 900 |

- Then `gih-*` steps (selfplay_gih.py) and `report-loso`: a text model fitted on two sets' self-play, tested on the third. Output is `mtg/data.nosync/heur-lab/report-loso.json` (copied to `results/`).
- Yardsticks: 17Lands GIH and ATA per set (measurement only).
- Phase's AI is one of the two self-play players.

## Decision rule
None set before.

## Results
Spearman ρ with 17Lands GIH WR; no human data was used to make the values.

| Set | Phase self-play | Heuristic self-play | Human pick order (ATA) | rules2 (text, frozen) |
|---|---|---|---|---|
| KTK | **0.61** | 0.49 | 0.68 | 0.35 |
| FDN | 0.53 | 0.23 | 0.71 | 0.35 |
| DSK | about 0.10 | about 0.13 | 0.71 | 0.23 |

- Leave-one-set-out text models (fitted on two sets, tested on the third): 0.0–0.33, below the frozen hand rules everywhere.
- DSK's worst self-play cards are removal and tricks that humans rate well: Get Out, Turn Inside Out, Vengeful Possession, Untimely Malfunction.
- DSK engine coverage at the time: 89%.

## Verdict
- Self-play values carry over to KTK, a simpler on-board set (0.61, near the human 0.68).
- They collapse on DSK, which is full of instants. The player can't use tricks, and some cards are missing.
- Text models don't generalise to unseen sets with about 230 cards per set.
- Text is a prior for new sets only. DSK is a useful canary for play bugs.

## Next
- Recommended in `HEURISTIC_REPORT.md`: keep rules2 frozen as round-0 values for new sets, and revisit DSK once the engine queue reaches it.
- Fed the card2vec work, which is another agent's area.
- Don't re-weight rules2 by self-play again; it was worse everywhere.

## Sources
- `mtg/HEURISTIC_REPORT.md` (44a6f44).
- `mtg/data.nosync/runs/heur-lab-r3/log.jsonl` (step list and timings).
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, assistant messages of 2026-12-19 06:01 and 11:14 UTC. They give the round-3 table: KTK 0.61/0.49/0.68, DSK about 0.10.
- Medium-high confidence. Per-set game counts were not recovered.
