---
id: 2026-09-08-tzolkin-mcts-cpuct-budget-ridge
title: MCTS c_puct x simulation budget ridge (depth, not width), v6 platform
area: tzolkin
kind: arena
status: done
started: 2026-09-08 01:35
ended: 2026-09-08 06:35
machine: mac
asked_by: user ("so what can we now do to make mcts better? Is it now scoring the same as greedy?", c022ad4d 2026-09-08 03:39 UTC); agent chose c_puct after sprobe
recorded: reconstructed (rs/docs/FINDINGS-mcts.md + MCTS subagent transcripts a162a80f17c9e919f (01:35-02:50 EDT) and ae043faafcbd8e8a9 (04:40-06:35 EDT))
related: [2026-09-08-tzolkin-mcts-v6-shallow-sweep, 2026-09-08-tzolkin-mcts-deep-resweep-pmin, 2026-09-08-tzolkin-mcts-w9-headline-ridge-top]
---

## Question
Was the simulation budget flat because `c_puct_init = 2.0` (calibrated for values in (-1, 1)) kept every descent inside one turn?
If so, what (c_puct, budget) is best, and is the gain depth or just CPU?

## Setup
- Recovered code lives in the sibling records' `code/` folders. They are not duplicated here:
  - the `mc/` tools and the 01:35-02:50 runs: [v6-shallow-sweep/code](../2026-09-08-tzolkin-mcts-v6-shallow-sweep/code/);
  - the 04:40+ ridge job lists `w17`-`w22`, `frontier.py` and commands: [deep-resweep-pmin/code](../2026-09-08-tzolkin-mcts-deep-resweep-pmin/code/).
- Code: `arena_v6` (built 00:43, pre-`d7b4e42` evaluator). `arena_v7` adds the `deep` preset (sugar for `cp=0.02`, pinned by `rs/tests/search.rs`). The `Mcts::depth_stats` counters come in v6.
- Runs (baseline `mcts:2048:heuristic:quality`, seed 3000000, solo):
  - `c-cpX` (cp sweep at 2,048);
  - `x-SIMScpC` (the deep ladder);
  - `g-*-vs-greedy`, `ab-8192cp002`, `pr-8192cp002` (`--mode pairs`);
  - `j-8192-cp0005-cpb3000`.
- Probes: `bin/sprobe budget` with `SPROBE_CP`/`SPROBE_CPB` (descent depth), `sample` profiler, `/usr/bin/time -l` (RSS).
- Cost: `mc/cost.sh`.

## Decision rule
Standing rule only (interval must exclude zero). The ship decision was made on paired contrasts at a fixed budget.

## Results
Depth (`sprobe budget`):
- At 2,048 sims the mean descent is 8.0 sub-decisions at cp=2.0, 21.8 at 0.06 and 48.3 at 0.02.
- At cp=0.02 the depth hardly moves with budget: 56.1 (8,192) to 60.9 (65,536). **`cp` sets depth; budget does not.**

Ridge, centred against the champion (v6, `null-self` = -0.10, 374 blk):

| sims | cp=2.0 | cp=0.06 | **cp=0.02** | cp=0.01 | cp=0.005 | ms/turn |
|---|---|---|---|---|---|---|
| 2,048 | 0 | **+1.04** (264) | +0.70 (114) | -0.13 | -1.34 | 14.4–19.3 |
| 4,096 | — | — | **+4.64** (72) | — | — | 71.6 |
| 8,192 | +0.42 (352) | +1.94 | **+5.99 (353)** | +3.74 | +4.12 | 157.6 |
| 16,384 | +0.56 | — | **+7.94** (45) | — | — | 366.0 |
| 32,768 | +0.14 | — | **+9.29** (120) | +9.02 | — | 775.4 |
| 65,536 | — | — | +11.75 (14) | — | — | 1,656.6 |

Paired contrasts:

| contrast | centred | 95% CI | paired blk |
|---|---|---|---|
| `8192:cp=0.02` − `8192:quality` (fixed budget) | **+5.93** | +4.27..+7.59 | 47 |
| `32768:cp=0.02` − `8192:cp=0.02` | **+2.45** | +1.39..+3.50 | 99 |
| `65536` − `8192` (cp=0.02) | +3.15 | +0.06..+6.24 | 14 |
| `32768:cp=0.01` − `32768:cp=0.02` | +0.25 | -3.51..+4.01 | 15 |

- The 02:40 entry said "ship 8,192, 32,768 not proven" at 23 blocks. 99 blocks reversed it.

CPU-matched comparison:
- `mcts:16384:quality` (187 ms/turn) scores +0.56.
- `mcts:8192:cp=0.02` (146 ms/turn) scores +6.59.
- Spending the budget on depth beats spending it on width by about 6 points at the same CPU.

Independent confirmations of `8192:cp=0.02`:

| opponent / mode | centred | win | blk |
|---|---|---|---|
| `heuristic:full` | +11.46 | 0.588 | 40 |
| alpha-beta `minimax:8:600000::greedy:capw=25` | +8.70 | — | 45 |
| `--mode pairs` | +3.83 | 0.668 (null 0.50) | 136 |
| old champion vs `heuristic:full` (for scale) | +3.35 | — | 142 |

Joint `(init, base)`:
- `cp=0.005,cpb=3000` +6.19 against `cp=0.02` +6.33: the same score by another route to depth.
- `c_puct_base=19652` makes the root's effective c a function of budget (0.12 at 2,048, 1.00 at 32,768).
- Separating root breadth (`cpb=4913`) does not pay: -0.83 (-2.44..+0.79, 54 blk).

Other measurements:
- **Memory**: RSS is 186 MB at 2,048 and 412 MB at 8,192:cp=0.02. Two 65,536 runs at concurrency 4 were killed silently.
- **Profile at cp=0.02**: `Mcts::simulate` takes 11,367 samples against `eval::*` at ~1,850. The search is descent-bound; the earlier "`Choice` sort is the lever" is a cp=2.0 fact.
- **Threading**: deliberately not attempted. At fixed CPU, threads add no simulations. The exchange rate is +1.22 per doubling at 2.2x the CPU.

## Verdict
- The simulation axis was never dead: one constant at a fixed budget is worth +5.93 (v6).
- The optimum `cp` falls with budget (0.06 at 2,048, 0.02 at 8,192) and then stops falling (0.01 ≈ 0.02 at 32,768).
- **Depth is the axis; budget is its support.**
- All numbers here are on the pre-`d7b4e42` evaluator (v6). Absolute margins do not transfer; the structure does.

## Next
- Champion `mcts:8192:heuristic:cp=0.02` (OVERNIGHT.md 04:30, `5318276`).
- Led to the re-sweep of every `cp=2.0` verdict and to `pmin=2` ([2026-09-08-tzolkin-mcts-deep-resweep-pmin](../2026-09-08-tzolkin-mcts-deep-resweep-pmin/README.md)).
- `MctsConfig` default `c_puct` deliberately unchanged, because the right value depends on budget. Use the `deep`/`deeper` presets.
- Do not re-test `max_edges`/`widen_*` in the deep regime: they are inert or exact no-ops.

## Sources
- `rs/docs/FINDINGS-mcts.md` entries 01:35, 01:45, 02:05, 02:15, 02:20 (×2), 02:25, 02:35, 02:40, 02:45, 02:47, 02:50, 04:40, 04:50, 04:52, 05:00 (threading, ridge), 06:35 (ridge final).
- `rs/docs/OVERNIGHT.md` champion table; `git show 5318276 5619893`.
- Confidence: high for the logged tables. Run files lost.
- Subagent transcripts `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a162a80f17c9e919f.jsonl` and `agent-ae043faafcbd8e8a9.jsonl`.
