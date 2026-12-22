---
id: 2026-09-07-tzolkin-eval-salvaged-table-and-av-sweeps
title: Evaluator — derived space table, ACTION_VALUE x TEMPO sweep, structural ideas (salvaged S1–S6)
area: tzolkin
kind: arena
status: done
started: 2026-09-07 20:43
ended: 2026-09-07 23:33
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md S1–S6, F1, F2, F5d; the measuring agent was killed and a successor re-analysed its JSONL; plus September session transcripts)
related: [2026-09-07-tzolkin-eval-tempo-per-round, 2026-09-07-tzolkin-eval-term-repricing]
---

## Question
The brief for the evaluator workstream: (a) can the hand-written `space_value` table be replaced
by one derived from the `Effect`s each space emits; (b) is `ACTION_VALUE` too high, jointly with
`TEMPO_PER_ROUND`; (c) do structural ideas (charge a placed worker, contention, hand-worker credit,
corn depth, building colour, extra gates) help?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers.". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Code: `bin/evalab` (commit `3a495e6`, `rs/src/bin/evalab.rs`): rotation blocks (one seed, four
  seatings, candidate in one seat vs committed evaluator in three); null centred score 0, null win
  0.25; 95% t intervals; block is the unit. Variant names decoded by `variant()` in evalab.rs
  (table in FINDINGS-eval "Filename → meaning").
- Baseline `head` = `src/eval.rs` at `3a495e6` (`av=1.2, tempo=0.52`).
- Agents: `greedy:64` (one ply over 64 sampled moves) and `mcts:256`; both arms same effort.
- Scale: 150 blocks (600 games) per cell unless noted; `chargecontendav04` 600 blocks.
- Diagnostics (successor run): `evalab --cost --corpus 40`, `--spacetab` over 1500 positions.
- Analysis script `<scratch>/an.py` (original version recovered in `code/a2a0a2_001_an.py`).

## Decision rule
none set (screening wave).

## Results
Derived table (S1/F2), centred vs head, greedy:64 / mcts:256:

| variant | greedy:64 | mcts:256 |
|---|---|---|
| `flat` (gates removed) | −32.18 [−33.04, −31.33] | −40.14 [−40.85, −39.43] (win 0.000 in 600) |
| `derived` | −27.86 | — |
| `derived-floor` | −27.57 | — |
| `derived-probed` | −27.43 | — |
| `derived-scaled` ×0.60 | −28.39 | — |
| `derived-static` | −26.88 | −22.29 |
| `gates` (3 extra) | +0.01 | −0.02 |
| `defer` (4 deferred-payoff spaces only, F5d) | +0.14 [+0.03, +0.26] | +0.05 |

- Derived is a different *ranking*: research priced at 1/25 of hand, resource spaces 2–3x;
  worker destination agrees with hand table only 76.6% of the time. `Derived` costs 40.9 µs/call
  (329x head's 94.9 ns) — never a search evaluator (F1).

`ACTION_VALUE` x `TEMPO_PER_ROUND` (S3), greedy:64 / mcts:256: monotone better as `av` falls from
1.2; ridge at `av≈0.0–0.2, tempo≈0.70–0.90`, worth **+11 to +12 greedy / +4.7 to +5.1 mcts**.
Greedy reads ~2.2x MCTS.

Structural (S4), greedy / mcts: `charge` +0.10 / **+2.07***; `contend` +0.57* / +0.95*;
`hand` **+3.32* / −3.28*** (opposite signs); `hand2` +0.46 / −4.73*; `corn` −0.37 / +0.19;
`colour` +0.02 / +0.02.

Combinations (S5): best `chargecontendav04` at 600 blocks **+10.66 [+9.98, +11.34] greedy /
+5.73 [+5.16, +6.29] mcts:256**; +6.07 at mcts:1024 (100 blk). `av` 0.2–0.6 a plateau inside it.
`charge` and raised tempo are alternatives, not additive.

## Verdict
The hand table's affordability gates are most of its value and its ranking is the rest; deriving
it from effects throws away the interaction (dead in three ways: floor, probed price list, scale).
`ACTION_VALUE` is far too high. S6 recommended `charge + contend + av 0.2–0.6` — superseded the
same night by the term re-pricing (`board`/`temple` scales), which beat it by ~+7 paired.

## Next
- [2026-09-07-tzolkin-eval-term-repricing] (F3–F16).
- Do not retry: derived/effect-priced space tables (also killed by `calib` and the gear tilt, see
  [2026-09-08-tzolkin-eval-promise-diagnostic]); `flat`; extra gates; `contend` (subsumed by board
  re-price, F9); `hand` credit.

## Sources
- `rs/docs/FINDINGS-eval.md` S1–S6 (salvaged), F1, F2, F5d. Commit `3a495e6` (evalab), `3f5992a`
  (findings log started).
- Raw JSONL `<scratch>/ab/*.jsonl` and `an.py` lived in a September scratchpad that no longer
  exists. Numbers are certain as written in the doc;
  start/end times inferred from commit times.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a3b04e991bee6808b (22:34–22:55 UTC); a1f60361f3e219e2c (22:59–00:43 UTC; ran the wave*.sh sweeps salvaged as S1–S6, committed 3a495e6); a2a0a2e009b6451b5 (00:44–00:56 UTC 09-08; wrote the original an.py). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
