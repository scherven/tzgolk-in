---
id: 2026-09-08-tzolkin-eval-cancelling-pair-audit
title: Evaluator — cancelling-constant audit and the board=0.8 framing artefact (F31–F34, F43, F46b)
area: tzolkin
kind: audit
status: done
started: 2026-09-08 06:20
ended: 2026-09-09 04:50
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F31–F34j, F42, F43, F46b and commits c2519fd, 3714c5c, 93a010b; plus September session transcripts)
related: [2026-09-08-tzolkin-eval-gear-scale, 2026-09-08-tzolkin-eval-deep-board-080, 2026-09-08-tzolkin-eval-concrete-vs-projected-shape, 2026-09-07-tzolkin-eval-tempo-per-round]
---

## Question
Every constant that exists to cancel/damp/gate another was fitted against an older `eval.rs`. Re-swept
against the *shipped* evaluator, are any of them now wrong? And does `BOARD_SCALE` keep climbing
past 0.65 (F31 read +2.17 at 0.80)?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."; 2026-09-08 03:49 UTC: "From this point you'll have about 18 hours where you will be the only one using this computer. Run whatever long-lasting experiments you want". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Binaries `evalab-p23` (rev `6afe5fc`, shipped evaluator; driver `<scratch>/f4/drive.sh`, files
  `<scratch>/f3/ab/n_*`), later `evalab-p25` (rev `48c39bd`, board 0.8; `<scratch>/f6/ab/w3_*`).
- `--base head` head-to-heads; greedy:64 400–800 blk, mcts:256 400, deep `mcts:1024:cp=0.05` ~90 blk.
- Audit list (F33): `av`, `tempo`, `pal`, `chi`, `sp`, `tnear/tfar`, `acap`, `climb`, `rs`, plus
  `monu=0`, `ufl`, `sn2`.

## Decision rule
F31a/F32: land a constant only on a head-to-head against the exact evaluator it would replace —
never on a subtraction between two runs against an older field.

## Results
- **F31→F32 framing artefact**: vs a field of `board=0.5`, 0.80 read +2.68 greedy / +2.17 mcts; head-
  to-head vs shipped 0.65: **−0.03 [−0.44, +0.38] greedy / +0.02 mcts**. `board_position` is a
  contention term, so a fixed old field over-states it. Third instance of "a constant measured
  against one base is a different constant against another" (F29a, F30c, F31a).
- F34a (greedy 400, base board 0.65): `av` 0.0–0.4 all within ±0.05 (±0.04 CI) — inert plateau to
  zero; `chi` 0.7 and `sp` 2.2 at optima; `pal` 1.8 −6.26 (product with HUNGRY_CORN).
- F34d/f: `tnear/tfar` and `action_cap` inert (cap binds only while all seats have 3 workers, so
  `margin` cancels it).
- F33b/F34g `tempo`: greedy peak ~0.60 (+0.83*), mcts:256 0.60 **−0.55***; stays 0.52.
- F34h `climb=0.2` +0.13* greedy only; deep −0.08 (F46b).
- F34i: `pal × (1+pneed)` iso-product line all within ±0.25 — one degree of freedom.
- F34j: `chi=1.0, sp=1.2` −1.38*; skull premium cannot substitute for the Chichen scale.
- `monument_outlook` deletion: +0.19 on old base (p21) → **−0.20* mcts:256** vs board 0.65 (F34e) →
  free on all four agents vs board 0.8 (F42; deep +0.24 ns). Not deleted.
- F43 (board 0.8, greedy 800): table identical cell-for-cell to F34a; `ufl=0.1` exactly +0.0000 in
  656 blocks — `URGENCY_FLOOR` provably never binds (F43a, test added in F47a). `sn2=0.75` +1.39*,
  `tempo=0.60` +1.17* greedy.
- F46b deep (~90 blk): `av=0` −0.03, `tempo=0.60` +0.05, `sn2=0.75` −0.43, `climb=0.2` −0.08,
  `rs=0.5` −0.13 — nothing survives.

## Verdict
No cancelling constant moved: three tables (board 0.65, board 0.8, deep) agree. `ACTION_VALUE`
and `action_cap` are inert (deletion candidates), `URGENCY_FLOOR` is dead code. Greedy-only gains
(`tempo`, `sn2`, `climb`) do not transfer to search agents.

## Next
- Stated in F49: **do not re-sweep the cancelling pairs again**; question closed.
- Deletions available as code clean-ups: `monument_outlook`, `URGENCY_FLOOR`, `ACTION_VALUE`.
- `BOARD_SCALE` by depth: [2026-09-08-tzolkin-eval-deep-board-080].

## Sources
- `rs/docs/FINDINGS-eval.md` F31, F31a, F32 (framing), F33, F33a, F33b, F34, F34a, F34d–F34j,
  F42, F43, F43a, F46b; commits `93a010b`, `c2519fd`, `3714c5c`, `2246b15`, `570190e`, `adc1f00`.
  Two measurers co-wrote this file (F33c numbering note). Raw files lost; drivers (`nq.sh`, `drive.sh`, `*.jobs`, `kjob.sh`) in `code/`; numbers certain as written.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a7a292599952c07dc (10:27–10:34 UTC); aee5cd089ea9a0723 (10:35–11:26 UTC; the second measurer, nq.sh/drive.sh); F43/F46b cells ran under af25cc40062a4216b (scripts in the shape record). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
