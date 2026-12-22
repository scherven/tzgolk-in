---
id: 2026-12-14-tzolkin-arch-restart-test
title: Tzolk'in Architecture restart test (pre-registered; shelved before it started)
area: tzolkin
kind: test
status: stopped
started: 2026-12-14 15:05
ended: 2026-12-15 19:01
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/ARCH-RESTART.md, rs/data.nosync/arch/test.log, commits 23c9217/3012c6e/0738666, session transcripts 8a8c5622 and d34fba56, memory note local-maximum-tests)
related: [2026-12-14-tzolkin-arch-stored-games, 2026-09-22-tzolkin-loop-final-deep-races]
---

## Question
Is early Architecture weak, or did the AI never learn to use it? It was set up as the
Tzolk'in twin of the Brass Pottery restart test (`selfplay/LEAGUE.md`) after the user
asked whether refused strategies mean an unbalanced game or a missed local maximum
("now set up the same test for tzolk'in architecture", 2026-12-14). The answer
decides whether to fix training (curriculum starts, evaluator repair) or accept the
AI's style. The stored-games analysis (2026-12-14-tzolkin-arch-stored-games) left two
suspects: the hand-written evaluator's price and the net's lack of practice.

## Setup
- Code: commit 23c9217 (`rs/tools/arch_test.py`, `rs/src/bin/archplay.rs`,
  `archstarts.rs`, `archfit.rs`, `trackstats.rs`; `selfplay.rs` start positions;
  `phase.rs` `ARCH_REPAIR`, opt-in via agent spec `@0.5+arch`; `record.rs`), doc
  `rs/docs/ARCH-RESTART.md` (3012c6e wording fix; 0738666 "shelved" note).
- Planned runs (`arch_test.py`, `Full` sizes):
  0. `repaired`: genm0004 with the repaired price vs genm0004 as is, no training.
  1. Three arms, each 4,000 self-play games by genm0004 at 2,048 sims (500-game
     chunks), then 2,000 training steps from genm0004: `control` (normal), `starts`
     (40 % of games begin at a stored position where a seat has just reached
     Architecture 1, 2 or 3, equally likely), `both` (starts + repaired price).
  2. Each net plays one seat against three control seats at 512 sims: 200 deals × 4
     seats from the setup, and 300 held-out positions per level.
- Start positions (in `rs/data.nosync/arch/`, not in git, kept):
  `target/release/archstarts data/arch/train 4000 data/replay-gen0025 data/replay-genm0001 data/replay-genm0002`
  and `target/release/archstarts data/arch/held 400 data/replay-genm0003`
  (files `train-arch{1,2,3}.bin`, `held-arch{1,2,3}.bin`).
- Launch: `selfplay/tools/service.py start tzolkin-arch --log rs/data.nosync/arch/test.log -- /usr/local/bin/python3.12 rs/tools/arch_test.py --wait brass-pottery`
  (queued behind the Brass Pottery test). Estimated ~31 h.
- One seed per arm. Nothing writes to `data/net/ckpt`, so the ladder never sees
  these nets.
- Smoke: two toy runs (`--smoke`, 48 games, 30 steps, 32 sims) on 2026-12-14,
  including SIGTERM/resume checks; `results/smoke-2026-12-14.txt`.

## Decision rule
Written before any full run (`rs/docs/ARCH-RESTART.md` "The rule"):
1. **Learned to use it**: from held-out positions with level 3 just reached, the seat
   scores at least 1 point more than control does in the same positions, clear of 0
   (95 %).
2. **Chooses it early**: in normal games, its seat holds level 3 by day 17 in at least
   3 % of games and at least twice as often as its control opponents.
3. **Strength**: its centred score against three controls is clear of 0 (95 %);
   resolution about ±0.7 points.

| 2 early | 3 strength | reading |
|---|---|---|
| yes | gain | It was missed. Repeat with a second seed, then adopt. |
| yes | no difference | A fair alternative. |
| yes | loss | Early Architecture really is weak; the good early seats had good deals. |
| no | any | Practice did not make it worth its blocks. If 1 is yes, the price is the obstacle. |

If `repaired` (no training) already gains, the hand-written evaluator was the cause;
if only `both` moves, it took both. Criterion 2 was tightened between the two smoke
runs (from "≥ 3 %" to "≥ 3 % and twice its opponents"), before any full run.

## Results
None. `rs/data.nosync/arch/test.log`:

    2026-12-14 15:05:39  waiting for brass-pottery to stop
    2026-12-15 19:01:41  stopped; start again to resume

The service waited behind `brass-pottery` and was stopped on 2026-12-15 19:01 before
stage 0 began; `arch/nets`, `arch/play` and `arch/replay` are empty. The smoke runs'
numbers are toy-scale and say nothing about Architecture.

## Verdict
Not run. The user cancelled it to free the Mac: "cancel the architecture test, but
keep it in reserve so we can run it when there's time" (2026-12-15). The question is
still open; the agent's prior before the run was "better than even odds that a
trained agent makes it pay at least sometimes" (a guess, not evidence).

## Next
- To run it (from `rs/docs/ARCH-RESTART.md`):
  `python3.12 selfplay/tools/service.py remove tzolkin-arch` then
  `python3.12 selfplay/tools/service.py start tzolkin-arch --log rs/data.nosync/arch/test.log -- /usr/local/bin/python3.12 rs/tools/arch_test.py --wait SERVICE-TO-WAIT-FOR`.
  Ask the user first (memory `local-maximum-tests`: "Don't start it without asking").
- Read the verdict at the end of `test.log` against the rule above; don't change the
  rule afterwards.
- A gain would need a second seed before adoption.

## Sources
- `rs/docs/ARCH-RESTART.md` (rule, runs, shelving note), `rs/data.nosync/arch/test.log`, directory listing of `rs/data.nosync/arch/`. Certain.
- Commits 23c9217, 3012c6e (2026-12-14), 0738666 (2026-12-15). Certain.
- Session transcript `8a8c5622-…jsonl` 2026-12-14 19:46–20:06 UTC (request, smoke runs, queueing) and `d34fba56-…jsonl` 2026-12-15 23:59 UTC (the user's cancel). Certain.
- Memory note `memory/local-maximum-tests.md`. Certain.
