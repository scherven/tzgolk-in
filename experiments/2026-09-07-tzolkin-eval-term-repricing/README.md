---
id: 2026-09-07-tzolkin-eval-term-repricing
title: Evaluator — re-price board, temple and ACTION_VALUE (landed 94d85f3), incl. F13 retraction
area: tzolkin
kind: arena
status: done
started: 2026-09-07 23:33
ended: 2026-09-08 00:19
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F3–F16 and commit 94d85f3; plus September session transcripts)
related: [2026-09-07-tzolkin-eval-salvaged-table-and-av-sweeps, 2026-09-08-tzolkin-eval-knob-screen-research-corn, 2026-09-07-tzolkin-plan-prior-value]
---

## Question
Why does the evaluator over-read a half-finished turn (mid-turn drift), which term is mis-priced,
and what are the right overall scales of `board_position`, `engine_value` (`ACTION_VALUE`) and
`temple_outlook`? Should S6's `charge + contend` land?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."; 2026-09-08 03:49 UTC: "From this point you'll have about 18 hours where you will be the only one using this computer. Run whatever long-lasting experiments you want". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Code: `bin/evalab` grown in this run (`--midturn`, `--terms`, `board=`/`engine=`/`temple=`/
  `held=`/`monu=`/`starve=` post-multipliers on `Components`), committed in `94d85f3`;
  `src/eval.rs` landing in `94d85f3`.
- Diagnostics: `evalab --midturn --corpus 60 --take 3000` (2445 turn roots), `--terms` over 4000 roots.
- Arena: 150 blocks per cell, greedy:64 and mcts:256 vs `head` (3a495e6/3f5992a evaluator);
  landing candidates 600 blocks; clean re-measure on one binary with
  `--base 'av=1.2,board=1.0,temple=1.0'` on greedy:64, greedy:full, mcts:256, mcts:1024.
- Runner `<scratch>/run.sh` (with mkdir lock after F6) and `an.py` (dup-seed guard, `-b` base check): `run.sh` versions in `code/`; `an.py` original in the salvaged record's `code/` (later edits adding the guards not recovered).

## Decision rule
Implicit in-file rule after F13/F14: never land on greedy evidence alone; check plateau edges;
never edit `eval.rs` while a measurement is in flight.

## Results
- Mid-turn drift (F3/F4): head reads −1.8 at turn root, up to +2.70 above the finished turn at
  depth 5. Per-term: `board_position` is +8.56 at depth 5 (80% of its 10.6 mean); `engine` 19.5 and
  `board` 10.6 are 30 of a ~43-point estimate; `monument` 0.18 (inert). `charge` cuts drift 7.5x.
- Re-pricing (F5, 150 blk, greedy / mcts): `board=0.5` +10.48 / +9.04; plateau 0.35–0.50;
  `board=0.5,charge` **−12.09 / −9.95** (double fix of one double count); `board=0.5,av=0.4`
  +17.54 / +12.54, beats S6 by ~+6.8 paired.
- Joint grid (F7): peak `board=0.5, av=0.2–0.4`, +18.6 greedy / +12.6 mcts.
- Temple (F8/F9): alone monotone up 0.5→1.4 (`temple=0.5` −14.1/−14.5; 1.4 +6.0/+6.25); on top of
  corrected board/engine joint peak 1.4 (+0.91/+1.41 paired). Plan workstream's negative temple
  weight was collinearity. `contend` on top: +0.30 / −0.25 — nothing.
- 600-block confirmation (F10): `av=0.2` +19.18 / +14.39, beats `av=0.4` by +0.71*/+0.38* paired.
- **F13 (retracted)**: "`av=0` is a cliff only MCTS sees" (−6.84 mcts). **F14**: the MCTS prior
  (`mcts.rs:1573`) calls `eval::heuristic` directly, and a concurrent `cargo test` rebuilt the
  shared binary mid-sweep; base-column spread 6.73 pts proved two platforms.
- Clean landing numbers (F15), vs pre-landing evaluator:

| agent | blocks | centred | win |
|---|---|---|---|
| greedy:64 | 150 | +19.52 [+18.37, +20.66] | 0.510 |
| greedy:full | 150 | +21.09 [+19.92, +22.25] | 0.523 |
| mcts:256 | 150 | +7.46 [+6.40, +8.53] | 0.354 |
| mcts:1024 | 100 | +7.63 [+6.42, +8.85] | 0.330 |

- Tests 169 pass; `--eqcheck` 0e0 over 16,016 pairs (F16).

## Verdict
Landed `94d85f3`: `ACTION_VALUE 1.2→0.2`, `BOARD_SCALE 0.5`, `TEMPLE_SCALE 1.4`. The board
over-pricing and mid-turn drift are one bug (double count with `engine_value`). `charge` and
`contend` not landed. F13 is retracted; `ACTION_VALUE` inside 0.2–0.4 unresolved on the new prior.
The +14.39 MCTS figure first recorded in F10/F11 is superseded by +7.46.

## Next
- `plan.rs` weights must be refit (F12) — cross-workstream.
- Knob screen on the landed evaluator: [2026-09-08-tzolkin-eval-knob-screen-research-corn].
- Methods kept for all later work: pinned binaries, `an.py -b` base-column check, one writer per file.

## Sources
- `rs/docs/FINDINGS-eval.md` F3–F16 (F13 struck through, F14/F14a), commits `3f5992a`, `94d85f3`.
- Raw files `<scratch>/ab/*`, `diag1.txt`, `midturn1.txt`, `terms1.txt` lost with the September
  scratchpad. Numbers certain as written in the doc and commit message.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a7c1ecfd3d6dd312c (09-08 03:33–04:18 UTC; committed 94d85f3). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
