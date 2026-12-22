---
id: 2026-09-09-tzolkin-net-warmstart-races
title: Races — warm-start net and ft-champ@0.5 blend as the leaf value inside the champion's search (2,048 and 8,192 sims)
area: tzolkin
kind: arena
status: done
started: 2026-09-09 10:58
ended: 2026-09-09 14:08
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/FINDINGS-net.md N11, N13, N19-N22; STATUS.md; transcript c022ad4d subagent a119bbf8; see Sources)
related: [2026-09-09-tzolkin-net-warmstart-value-fit, 2026-09-09-tzolkin-net-champ-finetune-scaling, 2026-09-09-tzolkin-compute-net-in-arena-cost]
---

## Question
Does the trained value head beat `eval::heuristic` **as the leaf evaluator inside the same search**? The brief: "Compare `mcts:8192:<net>` against `mcts:8192:heuristic:deeper` at matched simulations, not against `random`." Under `Priors::OnePly` the prior is always `eval::heuristic`, so swapping the `EVAL` field changes the leaf value only.

## Setup
- Binary: pinned `bin2/arena` sha256 `8148e534…` at git `0fd36d9` (+ dirty `record.rs`/`train/` only; `eval.rs`, `mcts.rs`, `tree.rs` clean). Durable copy `rs/data.nosync/net/bin/arena-0fd36d9` + `PROVENANCE` (copied to `results/`).
- Launcher `race.sh` (uncommitted, verbatim in `code/race.sh`); launches in `code/race_launches.sh`. All `--mode solo` (1 candidate seat vs 3 baseline seats, all searching), `--resume`, one writer per file.
- Races: `cc-control` mcts:512:heuristic vs itself; `h2-cp` mcts:2048:warm-s2053:cp=0.06 vs mcts:2048:heuristic:cp=0.06; `h8-net` mcts:8192:warm-s2053:deeper vs mcts:8192:heuristic:deeper; `b2-ft05` mcts:2048:ft-champ@0.5:cp=0.06 vs heuristic; `b8-ft05` mcts:8192:ft-champ@0.5:deeper vs champion. Abandoned: `c8-control` (8,192 self-race) and `b8-blend07` (warm-s2053@0.7), both killed at 0 blocks by a `pkill -f` that also took `h8-net` down (N14).
- Baseline `mcts:8192:heuristic:deeper` is bit-identical to the FINAL-LADDER agent (+9.21 vs heuristic:full).

## Decision rule
Project standard: never call an effect smaller than its interval an improvement; block (4 games) is the unit; null win rate 0.25.

## Results

| race | blocks | centred ± 95% CI | win | verdict |
|---|---|---|---|---|
| cc-control | 50 | −0.43 (−1.73, +0.88) | 0.246 | noise floor ±1.3 |
| h2-cp (net alone, 2,048) | 100 | **−6.92 (−7.57, −6.26)** | 0.044 | WEAKER |
| h8-net (net alone, 8,192) | 24 | **−2.71 ± 1.50** | — | WEAKER |
| b2-ft05 (blend, 2,048) | 100 | **+5.07 (+4.30, +5.84)** | 0.431 | STRONGER |
| b8-ft05 (blend, 8,192) | 28 | **+1.76 ± 1.22** | 0.280 at 25 blk | STRONGER |

Costs: h2-cp 6,673 s user CPU (100 blocks), b2-ft05 7,265 s, cc-control 230 s. Net side: mean batch 8.3-8.8, 85-107 µs/eval inside the net.

## Verdict
The warm-start buffer alone produces a leaf evaluator that **costs** the champion 2.71 points at 8,192 (6.92 at 2,048). The same net plus 400 champion games, blended 50/50 with the heuristic, **gains** 1.76 at 8,192 (5.07 at 2,048). Effects shrink with budget in both directions: a deeper search substitutes for its leaf evaluator. The 8,192 blend result is 28 blocks and only just clear of zero.

**Invalidated as a comparison basis later:** commit `9bfcb6e` (13:14 EDT the same day) changed three rules under this pinned binary without bumping `RULES_VERSION`; N23 says these numbers stand as a record but nothing later may be compared across that boundary.

## Next
- `docs/STATUS.md` (16:50) named `mcts:8192:ft-champ@0.5:deeper` the strongest raced agent; superseded hours later by p2000 (2026-09-09-tzolkin-net-f8-full-vs-champion).
- Kill races by PID, never `pkill -f NAME` (lost an hour of h8-net here).

## Sources
- `rs/docs/FINDINGS-net.md` N11, N13, N14, N16, N19-N22, N23; `rs/docs/STATUS.md` (commit `828fe50`).
- `c022ad4d-…/subagents/agent-a119bbf8c3e864c70.jsonl` (launches 14:56-15:30 UTC). The race JSONL files lived in the session scratchpad `logs/` and were **not** rescued (only session-2 `logs2/` was copied to `rs/data.nosync/races/`), so the numbers above come from the findings log only.
- Confidence: high for the logged figures; per-block data is lost.
