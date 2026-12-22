---
id: 2026-09-09-tzolkin-net-warmstart-buffer-audit
title: Is data/replay (200k heuristic:32 games) usable? Rules stamp, codec, contents, phase gap, and the bar eval::heuristic sets
area: tzolkin
kind: audit
status: done
started: 2026-09-09 10:30
ended: 2026-09-09 11:15
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/FINDINGS-net.md N1-N5; transcript c022ad4d subagent a119bbf8; see Sources)
related: [2026-09-07-tzolkin-net-runsh-first-loop, 2026-09-09-tzolkin-net-warmstart-value-fit]
---

## Question
Before training anything on the 10 GB warm-start buffer: does it still decode under today's rules and tree, what does it actually contain, and how good is the hand-tuned evaluator on it? The user: "Ok then go ahead and start the trained network" (09-09 14:28 UTC). The brief asked "(b) Is `data/replay/` usable — rules version, edge-order validity, and what the data's own strength implies? … If the data turns out to be unusable, say so early and clearly".

## Setup
- Code: `rs/src/bin/valprobe.rs` (new; committed `2846dda`), `selfplay --verify`, `train/features.py` through `src/ffi.rs` `tzolkin_encode_batch`, `train/check_manifest.py`. Pinned binaries in the session scratchpad `bin/` at git `0fd36d9`.
- Commands: `selfplay --verify data/replay/gen0000-000-20260907T141024Z.tzr`; `valprobe <shard> 40` (stride over 40,058 positions); `VALPROBE_PHASES=1 valprobe …` (920 positions re-evaluated under 7 phase tags). Verbatim calls in `code/valprobe_buffer_runs.sh`.
- Input: `data/replay/` (deleted since; not under `rs/data.nosync/` as of 2026-12-21), 21,550,717 records, producer `heuristic:32` at `944a06a`.
- Arms: `eval::heuristic` (today's), `root_value` stored in the records (the old heuristic that generated them), a 100-step SMALL net.

## Decision rule
From the brief: if the data is unusable, say so and regenerate self-play with the current champion.

## Results
- `--verify`: rules version 1 (current 1), 21,550,717 records, 200,000 games, 107.8 rec/game, mean score −14.7, **OK**; 30.9 s wall. `git diff 944a06a..0fd36d9` touches neither `state.rs` nor `tree.rs` (N2).
- Contents (N3): policy targets **0.0%** usable (all `policy_kind = NONE`); phases `Mode` 92.9%, `ExtraDay` 7.1%, other six 0; mean final score −14.7 vs ~50-61 for today's ladder agents; `root_value` r = 0.66 with `z_rel`.
- The bar (N4), 40,058 positions, rmse vs `z_rel`: `eval::heuristic` **0.2900** (r +0.755, top-1 0.611); stored `root_value` 0.3297; 100-step SMALL net 0.3154. Today's evaluator is 0.040 better than the one that wrote the games.
- Phase gap (N5): the 100-step net's value moves at most **0.014** when the phase tag changes to an unseen phase, vs rmse ~0.29. Not the binding problem.
- Seams (N1): TRAINING.md §7.1/§7.2 were stale — `features.py` already calls the real encoder (3,072 wide, 1,913 live columns), manifest 0 mismatches (MAIN 82 tensors / 4,332,376 params, SMALL 70 / 1,913,016). One `NameError` (`D_IN`) in `features.py __main__` fixed.

## Verdict
Decodable and rules-valid, but only a value-head warm start: no policy targets, two phases of eight, and games 48+ points weaker than the champion. The phase gap is small; provenance is the real problem (confirmed by 2026-09-09-tzolkin-net-warmstart-value-fit).

## Next
Value fit and the champion-distribution check (2026-09-09-tzolkin-net-warmstart-value-fit). Do not spend a day on phase-balanced regeneration for the phase gap alone (N5).

## Sources
- `rs/docs/FINDINGS-net.md` N1-N5 (committed `2846dda`).
- Brief and commands: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl` (Agent call "Train the network", 14:29:56 UTC) and `c022ad4d-…/subagents/agent-a119bbf8c3e864c70.jsonl`.
- Confidence: high (numbers from the live log); times are the subagent's window, approximate.
