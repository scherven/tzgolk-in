---
id: 2026-09-09-tzolkin-ladder-final
title: Final ladder on one pinned binary (f81666d), champion vs greedy and vs old champion
area: tzolkin
kind: arena
status: done
started: 2026-09-09 05:04
ended: 2026-09-09 07:33
machine: mac
asked_by: user (the overnight deliverable: "the strongest agent we have"; OVERNIGHT phase D headline race, re-run after eval.rs kept moving)
recorded: reconstructed (rs/docs/FINAL-LADDER.txt, commit 12c5b02 + main session transcript c022ad4d lines 3779-3836)
related: [2026-09-08-tzolkin-mcts-w9-headline-ridge-top, 2026-09-08-tzolkin-mcts-deep-resweep-pmin]
---

## Question
On one binary with nothing moving underneath it, how strong is the shipped champion?
Earlier headlines had moved +13.32 → +7.45 because `eval.rs`/`mcts.rs` changed between races.

## Setup
- Recovered, verbatim:
  - `code/run.sh`: the four serial races, with `--concurrency 6/6/2/6`.
  - `code/final-ladder-launch.sh`: the build, pin and launch command, 2026-09-09 09:04 UTC. It pinned `target/release/arena` at HEAD (`f81666d`) as `$SP/final/arena_final`.
- Code: one arena binary pinned at `f81666d`. That evaluator is shaped for the deep search: board 0.9, temple 1.2 (eval workstream, F41–F48).
- Command: the `arena` CLI, solo mode, four races run sequentially. The race script is not preserved.
- Races:

| race | candidate | baseline | games |
|---|---|---|---|
| control | `heuristic:full` | itself | 400 |
| champ8192 | `mcts:8192:heuristic:deeper` | `heuristic:full` | 800 |
| champ32768 | `mcts:32768:heuristic:deeper` | `heuristic:full` | 400 |
| champ_vs_old | `mcts:8192:heuristic:deeper` | `mcts:2048:heuristic:quality` | 400 |

## Decision rule
None beyond the control having to read exactly 0. It did.

## Results
`results/FINAL-LADDER.txt` (copy of `rs/docs/FINAL-LADDER.txt`):

| candidate | baseline | centred | 95% CI | win (null 0.250) | score cand vs base | blocks |
|---|---|---|---|---|---|---|
| `heuristic:full` | itself | +0.000 | +0.000..+0.000 | 0.250 | 50.39 vs 50.39 | 100 |
| `mcts:8192:heuristic:deeper` | `heuristic:full` | **+9.21** | +8.60..+9.83 | **0.564** | 58.12 vs 45.84 | 200 |
| **`mcts:32768:heuristic:deeper`** | `heuristic:full` | **+11.83** | +11.02..+12.64 | **0.676** | 61.35 vs 45.58 | 100 |
| `mcts:8192:heuristic:deeper` | `mcts:2048:heuristic:quality` | +5.87 | +5.14..+6.60 | 0.417 | 51.93 vs 44.11 | 100 |

## Verdict
- **`mcts:32768:heuristic:deeper` wins 67.6% of games against three copies of the strongest one-ply agent** (an equal player wins 25%), about 16 points ahead on raw score.
- `8192:deeper` is 4.5x cheaper (182 against 823 ms/turn) for about four fifths of the margin.
- The same contest read +13.32 (v8), then +7.45 (v9, after `c949bcf`), then +9.21 (`f81666d`). The evaluator was shaped for the search between the last two.
- The champ_vs_old row has no matched stateful null on this binary. v8's was -1.26 and v9's is unknown, so read it as indicative.

## Next
- This was the reigning Tzolk'in headline (rs/docs/STATUS.md) until the network blend `ft-champ@0.5` beat the heuristic leaf at 8,192 by +1.76 (28 blk). That work is the net workstream (`tzolkin-net-`).
- Open at the time: `mcts:32768` with the net leaf.
- The self-play loop (gen0022+) used this champion as anchor (`tzolkin-loop-`).

## Sources
- `rs/docs/FINAL-LADDER.txt`; `rs/docs/OVERNIGHT.md` § "The final ladder" and § "Why this number moved three times"; `rs/docs/STATUS.md`.
- `git show 12c5b02`.
- Confidence: certain (raw arena summaries committed). The race driver script is not preserved.
- Main transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl` lines 3779 (launch), 3798-3824 (progress), 3827 (copied to docs/FINAL-LADDER.txt). The user's original ask was c022ad4d line 1940 (2026-09-08 03:49 UTC): "At the end of the 18 hours, present me with the strongest agent you have".
