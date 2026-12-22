---
id: 2026-12-01-wingspan-search-options
title: Search options: PUCT c, q-normalisation, Gumbel root, F6 fix and subtree reuse
area: wingspan
kind: arena
status: done
started: 2026-12-01 ~21:25
ended: 2026-12-02 01:40
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-t0-diagnostics, 2026-12-02-wingspan-n4-search-knobs]
---

<!-- wingspan-backfill -->

## Question

Does any new search option (plan items I5, F6, I7) beat the plain search at equal sims? After qnorm and Gumbel lost, the user asked to "investigate qnorm and gumbel, then queue the extra arenas" (2026-12-02 00:10 local), and on reuse: "Yes, add reuse" (2026-12-02 08:56).

## Setup

- Options in `src/mcts.rs` (`e213d4d`, tests `d035d77`), arenas via `queue_tier2.py` (`decc0c7`); candidate `mcts:200:<ref>,mix=0.5,OPTION` vs the same without, 200 blocks, 4p all sets. Logged commits `ad0a8ea`; `f4aae22`.
- qnorm/Gumbel investigation: `examples/searchdiag` (`48747a4`, with the new `gnoise` option): 500 states, regret of each spec's pick vs the base pick and vs a reference (`data.nosync/experiments/searchdiag/run1.txt`, copied to `results/`).

## Decision rule

Keep if utility > 0.25 by CI; confirmation on seed 1047 for keepers.

## Results

| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |
|---|---|---|---|---|---|---|---|
| `T2-c-c0.25` | `mcts:200:<ref>,mix=0.5,c=0.25` | `mcts:200:<ref>,mix=0.5` | 0.237 ± 0.026 | 0.236 ± 0.03 | 0.19 ± 0.88 | 200 (800) | inconclusive |
| `T2-c-c0.5` | `mcts:200:<ref>,mix=0.5,c=0.5` | `mcts:200:<ref>,mix=0.5` | 0.263 ± 0.025 | 0.262 ± 0.03 | 1.32 ± 1 | 200 (800) | inconclusive |
| `T2-options-qnorm` | `mcts:200:<ref>,mix=0.5,qnorm=1` | `mcts:200:<ref>,mix=0.5` | 0.096 ± 0.016 | 0.079 ± 0.018 | -4.91 ± 0.77 | 200 (800) | drop |
| `T2-options-gumbel16` | `mcts:200:<ref>,mix=0.5,gumbel=16` | `mcts:200:<ref>,mix=0.5` | 0.176 ± 0.022 | 0.181 ± 0.026 | -10.21 ± 1.26 | 200 (800) | drop |
| `T2-options-qnorm+gumbel16` | `mcts:200:<ref>,mix=0.5,qnorm=1,gumbel=16` | `mcts:200:<ref>,mix=0.5` | 0.15 ± 0.021 | 0.15 ± 0.025 | -10.26 ± 1.37 | 200 (800) | drop |
| `T2-options-f6` | `mcts:200:<ref>,mix=0.5,f6=1` | `mcts:200:<ref>,mix=0.5` | 0.244 ± 0.023 | 0.242 ± 0.027 | -0.01 ± 1.01 | 200 (800) | inconclusive |
| `T2-options-reuse` | `mcts:200:<ref>,mix=0.5,reuse=1` | `mcts:200:<ref>,mix=0.5` | 0.314 ± 0.027 | 0.319 ± 0.032 | 3.45 ± 1 | 200 (800) | keep |
| `T2-options-reuse-confirm1047` | `mcts:200:<ref>,mix=0.5,reuse=1` | `mcts:200:<ref>,mix=0.5` | 0.328 ± 0.027 | 0.333 ± 0.032 | 3.25 ± 1.02 | 200 (800) | keep (rule: keep iff the first seed keeps and the confirmation's utility mean > 0.25) |

searchdiag (500 states): no variant chose better moves than the base by more than its CI (regrets within ±0.004 utility). qnorm and Gumbel make the visit distribution much peakier (`top` share 0.79 with qnorm vs 0.39), which hurts as a self-play target without improving choices.

## Verdict

Only subtree reuse kept (0.314 and 0.328 on two seeds). qnorm, Gumbel-16 and both together were clearly worse. PUCT c 0.25/0.5 and F6 were inconclusive.

## Next

reuse=1 was added as a self-play option at the user's request (`98c2bf8`, "self-play: reuse=1 keeps a search tree per seat"), but no ladder run turned it on: the `net_opts` of v2a, c2*, c3* and c4a have no `reuse` (memory note: "untested for targets"). Gumbel ruled out again for c3b (`c3b-temp-all-game` note).

## Sources

- `wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`): `T2-c-*`, `T2-options-*`. Certain.
- `wingspan/data.nosync/experiments/searchdiag/run1.txt`; session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl` (2026-12-02 00:10, 08:56 local).

