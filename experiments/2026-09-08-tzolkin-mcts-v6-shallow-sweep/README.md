---
id: 2026-09-08-tzolkin-mcts-v6-shallow-sweep
title: MCTS knob sweep at the shipped c_puct=2.0 (budget ladder, prior and PUCT knobs, nulls), incl. the contamination retraction
area: tzolkin
kind: arena
status: done
started: 2026-09-08 00:00
ended: 2026-09-08 02:30
machine: mac
asked_by: user ("Run whatever long-lasting experiments you want; try all of the above tweaks to mcts ... Run a full experiment of the best greedy agent vs the best mcts agent; run parameter tweaking experiments", c022ad4d 2026-09-08 03:49 UTC)
recorded: reconstructed (rs/docs/FINDINGS-mcts.md + MCTS subagent transcript a162a80f17c9e919f, 2026-09-08 04:02-06:55 UTC)
related: [2026-09-07-tzolkin-mcts-prior-edge-order, 2026-09-08-tzolkin-mcts-cpuct-budget-ridge]
---

## Question
With the one-ply prior shipped (`mcts:2048:heuristic:quality`), which MCTS knob or budget beats it?
The candidates were the budget, `c_puct`, `fpu`, `q_init`/`q_pseudo`, `pmin`, `prior_temp`, the prior source, the root pick, tree reuse and widening.
A second question: is the arena harness itself unbiased?

## Setup
- Recovered (the `mc/` tools), verbatim:
  - `code/lane.sh`.
  - `code/sum.v1-contaminating.sh`: the summariser that played junk blocks into live files.
  - `code/sum.v2-filtered.sh`.
  - `code/sum.py`: the read-only fix.
  - `code/pair.py`. A later in-place patch also drops seeds < 2e6; see line 498 in the log.
  - `code/pool.py`, `code/cost.sh`.
  - Job lists `code/w1-sims.txt`, `code/w2-knobs.txt`.
- Every arena, sprobe, cost and lane command, including the cp ridge waves, is in `code/arena-and-probe-commands.log` (122 calls).
- Code: pinned binaries `arena_v1..v6` (v1 = `3fe213e`). Each adds a default-off knob. They were certified identical at default on 24 games at seed 99000.
- Runs: `--baseline mcts:2048:heuristic:quality --seed 3000000 --mode solo`, one file per arm under `<scratch>/mc/runs/`. Names: `sims-N`, `low-N`, `c-cpX`, `p-*`, `q-*`, `r-pickq`, `s-*`, `null-*`.
- Probes: `bin/sprobe budget|mcts|values`.
- Cost: `mc/cost.sh` (user CPU, one spec per process, alternated).
- Tools: `mc/sum.py`, `mc/pair.py`, `mc/pool.py`, `mc/lane.sh`. These are all lost.
- Controls:
  - `null-self` (champion against itself);
  - `null-greedy` (stateless);
  - `null-256b`.

## Decision rule
Standing rule: the block is the unit, and never call an effect smaller than its interval an improvement. Spend arena time only on knobs `sprobe mcts` shows actually change moves.

## Results
**RETRACTION, part of the result.**
- What went wrong: `mc/sum.sh` summarised runs by calling `arena --resume` on the live file with no `--seed`. Between 00:15 and 00:53 it played 96–199 junk random-vs-random blocks into every file it touched.
- Effect: the junk pulled the means toward 0 and made paired differences exactly 0. It was caught by block counts rising by 99 in two minutes.
- Fix: `mc/sum.py` computes the statistic in Python; the junk was stripped (originals in `mc/dirty/`), and seeds below 2e6 are dropped. Every arena number before 00:53 is void.

Controls:

| control | centred | 95% CI | blk |
|---|---|---|---|
| `null-greedy` (stateless) | -0.01 | win 0.250 | 20+ |
| `null-self` (`mcts:2048:quality`) | **-0.10** | -0.61..+0.40 | 374 |
| `null-256b` (`mcts:256` vs itself) | **-1.09** | -1.96..-0.21 | 141 |

- `null-self` read +1.63 at 20 blocks. That was briefly written up as a harness bias, then retracted.
- The null depends on the agent: one candidate instance plays against three seats that share one `Mutex<Mcts>` (`bin/arena.rs:229`).

Budget ladder at `cp=2.0`, against the champion:

| sims | 1 | 8 | 32 | 64 | 128 | 256 | 8192 | 16384 | 32768 |
|---|---|---|---|---|---|---|---|---|---|
| centred | **-32.18** (win 0.000, 94 blk) | -14.48 | -2.25 | -1.21 | -0.75 | -0.24 | +0.62 (158) | +0.56 (47) | +0.14 (24) |

- The knee is between 32 and 128 sims (`128 − 32` = +1.44 paired, +0.29..+2.59), and the curve is flat above 256.
- The module header's "8x = +3.04" did not replicate: `rep-2048v256` paired against its own null gives **+0.03** (-1.84..+1.90, 43 blk).

Settled negatives:

| knob | centred | 95% CI | blk |
|---|---|---|---|
| `pick=q` | -2.41 | -3.88..-0.94 | 51 |
| `pmin=2` | -1.35 | -2.37..-0.34 | 96 |
| `priors=grad` | -0.77 | -1.49..-0.05 | 194 |

Inert at `cp=2.0`:
- `noreuse` -0.03 (131)
- `fpu` 0.0/0.6/1.2
- `k=8`, `nocap`, `wc=1,wa=0.75`, `cpb=1000`
- `pt` 0.5/1.5
- `priors=mixed` +0.38 (193)
- `pmarg`, `q0` 0.5/1/2

`sprobe` diagnostics:

| measurement | finding |
|---|---|
| 0.0% of value leaves beyond \|0.9\| | the tanh map is not saturated |
| `q0=4` | changes 0 of 405 turns |
| `cp=0.06` | changes 34% of turns |
| descent depth at `cp=2.0` | 5.6 (256 sims), 8.1 (2048), 10.8 (16384) sub-decisions: never reaches an opponent reply |
| `c_puct` at 2,048 sims | single-peaked at 0.06–0.12, worth about +1 (`cp=0.06` +1.06, +0.35..+1.76, 176 blk) |

Cost (user CPU per turn): champion 14.6 ms, `mcts:256` 1.35 ms, `mcts:8192` 83.5 ms. The one-ply prior costs 1.33x the uniform one.

## Verdict
- At `cp=2.0` nothing beats the champion by more than about a point.
- The budget is flat above 256 because the descent never leaves the player's own turn. That pointed straight at `c_puct`.
- Most "inert" verdicts here were later flipped at `cp=0.02`. Treat this record as describing a search that could not look ahead.

## Next
- Led directly to [2026-09-08-tzolkin-mcts-cpuct-budget-ridge](../2026-09-08-tzolkin-mcts-cpuct-budget-ridge/README.md).
- Standing rules born here:
  - never point the arena at a live run file;
  - run a matched null for every baseline;
  - compare runs that share a baseline and seeds paired;
  - run `sprobe mcts` before spending arena time.
- `dirichlet_eps` must not get a spec flag (00:12 entry).

## Sources
- `rs/docs/FINDINGS-mcts.md`: How to read a row; Design; Binaries; Filename → meaning; RETRACTION; entries 00:12, 00:26, 00:31, 00:45, 00:47, 00:53, 01:00, 01:15, 01:35, 01:45, 02:30 (all three).
- Committed in `5619893`/`eee9279`; `rs/src/bin/sprobe.rs`.
- Confidence: high for the logged tables. All run JSONLs and `mc/` scripts are lost (session scratchpad).
- Subagent transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a162a80f17c9e919f.jsonl`. It also covers the 01:35-02:50 EDT entries of the ridge record.
