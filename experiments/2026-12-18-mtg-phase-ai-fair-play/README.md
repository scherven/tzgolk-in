---
id: 2026-12-18-mtg-phase-ai-fair-play
title: Phase's play without cheating (play=K determinization) vs our heuristic on identical decks (Exp 0)
area: mtg
kind: test
status: done
started: 2026-12-18 23:47
ended: 2026-12-19 00:02
machine: mac
asked_by: user
recorded: reconstructed (mtg/HEURISTIC_REPORT.md, analyze.py output in transcript 4a81ad7f; see Sources)
related: [2026-12-18-mtg-phase-ai-drafter-review, 2026-12-19-mtg-heur-selfplay-values]
---

## Question
The user asked: "Let's try the phase test without cheating, and think about ways to tune the draft and play heuristics better". Phase's play search sees all hidden cards as shipped. How much of its edge over our heuristic survives when it can't? This decided whether phase's play is a real teacher and baseline (Exp 0 of `mtg/HEURISTIC_PLAN.md`).

## Setup
- Code:
  - fair mode `play=K`, committed later in 9941d19 ("phase agent hdraft and fair play");
  - `mtg/room/src/phase_agent.rs`: before every decision the opponent's hidden hand and library are resampled with phase's `determinize_opponents`. Phase then averages over K resamples inside search.
  - Residual leak: the resample draws from the opponent's real decklist.
- Built as `scratchpad/phase/mtg-fair` (`code/build_probe.sh`). Analysis: `code/analyze.py`.
- Commands (`code/run_arms.sh`): `mtg-fair run --format set:FDN --agents "<arm>*4,heuristic*4" --rooms 40 --seed 4242 --threads 3`. Arms:
  - `phase:hard:play` (cheat);
  - `phase:hard:play=1`;
  - `phase:hard:play=4`.
- Decks come from the same seed in every arm: phase drafts and builds for its 4 seats, our heuristic for the other 4. Only play differs between arms.
- Cost: about 25 s per room per thread, against about 2 s for the heuristic.
- Data: `/private/tmp/claude-501/s/619014157578/scratchpad/phase/{cheat,fair1,fair4}.jsonl` (scratchpad only, about 9 MB each).

## Decision rule
None written. Implicitly: if the fair arm keeps most of the cheat arm's edge, phase's play is worth keeping as a teacher and baseline.

## Results
Phase's win rate against the heuristic seats, 40 rooms, about 480 matches and about 320 games per arm, ±5.4 points:

| Arm | By match | By game |
|---|---|---|
| Cheat (perfect information) | 0.570 (273–206) | 0.604 |
| Fair K=1 | 0.554 (265–213) | 0.582 |
| Fair K=4 | 0.578 by match after the first 15 rooms (104–76) | 0.585 |
| Phase drafting only, both sides play heuristic (from the drafter review) | 0.473 | — |

- The by-game numbers and the final K=4 figure come from `mtg/HEURISTIC_REPORT.md`. The per-match lines come from `results/analyze_output.txt`.
- Cheating is worth about 2 points, within noise.

## Verdict
Phase's play is genuinely about 8 points better than our heuristic's on identical decks, without seeing hidden cards. It is worth keeping as a teacher and baseline. It is slow, at about 25 s per room per thread. K=4 adds nothing over K=1.

## Next
- `phase:hard:play=1:hdraft` (fair, our heuristic drafts) became the phase baseline arm in every later test (memory `phase-ai-baseline.md`).
- It was used as a self-play player in 2026-12-19-mtg-heur-selfplay-values.

## Sources
- `mtg/HEURISTIC_REPORT.md`, "Phase's AI: Keep" (commit 44a6f44).
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-19 04:45–05:14 UTC:
  - user quote at 04:45;
  - runs at 04:46–04:47;
  - analyze.py output at 04:56 and 04:58;
  - the summary at 05:14 ("55.4%… 57.0%").
- The by-game figures aren't in the copied output, so their computation is unknown; they're cited from the report.
- Medium-high confidence.
