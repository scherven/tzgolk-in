---
id: 2026-09-08-tzolkin-mcts-deep-resweep-pmin
title: Re-sweep of every c_puct=2.0 verdict at cp=0.02; prior_min_edges=2 and the `deeper` champion (v6 + v8)
area: tzolkin
kind: arena
status: done
started: 2026-09-08 04:40
ended: 2026-09-08 21:20
machine: mac
asked_by: agent (lowering c_puct changed what the search is; every knob measured inert at cp=2.0 needed re-measuring)
recorded: reconstructed (rs/docs/FINDINGS-mcts.md + MCTS subagent transcript ae043faafcbd8e8a9, 2026-09-08 08:34-11:25 UTC)
related: [2026-09-08-tzolkin-mcts-cpuct-budget-ridge, 2026-09-08-tzolkin-mcts-w9-headline-ridge-top, 2026-09-08-tzolkin-mcts-v6-shallow-sweep]
---

## Question
1. At `mcts:8192:cp=0.02`, do the knobs settled at `cp=2.0` keep their verdicts? The knobs: fpu, tree reuse, prior temp/source, pmin, q_pseudo, pick, widening, virtual loss.
2. Does the new champion hold on the evaluator that will ship (`d7b4e42`, binary `arena_v8`)?

## Setup
- Recovered, verbatim:
  - Job lists `code/w16-flip.txt`, `w17`-`w22`, `v8a`-`v8c.txt`, `w23-pmin.txt`, `w24-pmin8.txt`. These are written with a `mk()` shell helper and are unexpanded here; the helper's definition is in the command log at line 76.
  - `code/frontier.py`.
  - Every arena, sprobe and cost command: `code/arena-and-probe-commands.log` (93 calls).
- Code:
  - `arena_v6` for the re-sweep: one flag on top of `8192:cp=0.02` (runs `d-*`), paired on seed against `x-8192cp002` (353 blk).
  - `arena_v8` (HEAD `5318276`, fingerprint in `mc/bin/arena_v8.rev`): its own nulls (`v8-null`, `v8-null-greedy`), and confirmations against `heuristic:full`, the alpha-beta and `--mode pairs`.
  - `deeper` preset = `cp=0.02,pmin=2`, landed in `5619893` (`rs/src/mcts.rs`, `rs/tests/search.rs` pins).
- `sprobe mcts` for move agreement. `mc/cost.sh` for CPU.

## Decision rule
Standing rule (interval clear of zero, paired contrasts). The ship decision was made on `v8` only. Never pool `v8-` rows with `v6`.

## Results
Flips at cp=0.02 (v6, paired against `8192:cp=0.02`):

| flag | at cp=2.0 | **at cp=0.02** | 95% CI | paired blk |
|---|---|---|---|---|
| `fpu=0.6` | +0.21 inert | **-4.75** | -5.58..-3.92 | 195 |
| `fpu=0.0` | +0.31 inert | **-2.90** | -4.64..-1.15 | 61 |
| `noreuse` | -0.03 inert | **-2.00** | -3.26..-0.73 | 76 |
| `priors=grad` | -0.77 | **-4.04** | -4.72..-3.36 | 321 |
| `priors=mixed` | +0.38 inert | **-4.26** | -7.31..-1.21 | 13 |
| `pt=0.5` / `pt=2` | inert | -1.19 / +0.21 | | 261 / 258 |
| `q0=1,qn=16` | +0.42 inert | **-4.18** | -6.00..-2.35 | 38 |
| **`pmin=2`** | **-1.35 negative** | **+4.73** | +3.22..+6.24 | 50 |
| `pick=q` | -2.41 | -1.60 | -3.27..+0.08 | 30 |
| `nocap`, `k=8` | inert | +0.19, +0.06 | straddle 0 | 44, 19 |

- `vl=0` and `wc=1,wa=0.75` are **bit-identical** games: exact no-ops.
- `pmin=2` changes 48.5% of turns (51.5% agreement).

The `fpu=0.2` default was already at an interior optimum.

v8 (shipping evaluator), paired:

| contrast | centred | 95% CI | paired blk |
|---|---|---|---|
| `cp=0.02` − `cp=2.0` at 8,192 | **+9.85** | +8.29..+11.40 | 44 |
| `pmin=2` − `pmin=3` at 8,192 | +2.92 (28) → +3.06 (46) → +2.99 (53) → +2.33 (66) → **+2.78** | **+2.39..+3.16** | **600** |
| `32768:cp=0.02` − `8192:cp=0.02` | +5.58 | +2.65..+8.50 | 8 |
| champion − old champion, both vs `heuristic:full` | **+10.18** | +9.36..+11.00 | 203 |

v8 absolute, against a stateless opponent (`v8-null-greedy` = +0.00 exactly, win 0.250, 90 blk):

| candidate | vs | centred | win | blk |
|---|---|---|---|---|
| `mcts:2048:heuristic:quality` (old champ) | `heuristic:full` | +3.31 | 0.355 | 203 |
| **`mcts:8192:heuristic:deeper`** | `heuristic:full` | **+13.57** | **0.733** | 300 |
| same | alpha-beta `minimax:8:600000::greedy:capw=25` | +13.40 | 0.752 | 50 |
| same, `--mode pairs` | old champ | +7.61 | 0.893 (null 0.5) | 14 |

- The stateful null `v8-null` is -1.41 over 134 blocks: shared-instance asymmetry, specific to agent and platform. v8 rows against the MCTS baseline are quoted paired only.
- `pmin=2` cost: 1.15x at first, corrected later to 0.98x (free) in the same-sample measurement.

Memory:
- From 05:19 arenas were jetsam-killed (exit 137, silent) while swap sat at 78% and the eval workstream ran 10–42 `evalab` processes.
- Rule: `--concurrency 2` at most at 32,768. Check swap, not load.

## Verdict
- Nearly every cp=2.0 verdict flipped, by one mechanism: a 56-deep descent passes through mostly narrow or barely-visited nodes, so anything pricing those went from negligible to decisive.
- `pmin=2` is worth about +3 and is free.
- Both big findings got larger on the better evaluator (cp: +5.93 → +9.85).
- New champion: `mcts:8192:heuristic:deeper`.
- `pmin` × budget above 8,192 was left open here because of RAM. The 8-block +17.05 at 32,768 was later shown to be noise.

## Next
- `5619893` shipped `deeper`.
- The open questions went to [2026-09-08-tzolkin-mcts-w9-headline-ridge-top](../2026-09-08-tzolkin-mcts-w9-headline-ridge-top/README.md): does pmin stack with budget, and where does the ridge top out?
- Do not retry at a deep budget: `fpu`≠0.2, `noreuse`, `priors=grad|mixed`, `q_pseudo`, `pt<1`, `pick=q`, `vl`, widening knobs.

## Sources
- `rs/docs/FINDINGS-mcts.md` entries 04:40, 04:55, 05:00 (re-measure), 05:12, 05:39, 05:50, 05:53, 06:00, 06:05, 06:12, 06:23, 06:30, 06:37, 06:45, 06:55 FINAL, 07:00, 07:12, 21:20.
- `git show 5619893 07ec37a 189b54a`.
- Confidence: high for logged numbers. Run files lost.
- Subagent transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ae043faafcbd8e8a9.jsonl`.
