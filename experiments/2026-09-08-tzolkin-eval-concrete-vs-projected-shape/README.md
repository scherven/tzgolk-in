---
id: 2026-09-08-tzolkin-eval-concrete-vs-projected-shape
title: Evaluator — concrete-vs-projected shape for the deep search, anti-shape control, board 0.9 / temple 1.2 (landed f81666d)
area: tzolkin
kind: arena
status: done
started: 2026-09-08 09:40
ended: 2026-09-09 04:53
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F38–F49 and commits a9d3088, f81666d; plus September session transcripts)
related: [2026-09-08-tzolkin-eval-deep-board-080, 2026-09-08-tzolkin-eval-cancelling-pair-audit, 2026-09-09-tzolkin-ladder-final]
---

## Question
F34's hypothesis: a deep search wants the *concrete* terms (`board_position`, `liquidation`,
`held_premium`) louder and the *projected* ones (`temple_outlook`, `monument_outlook`,
`starvation_risk`, corn-income forecast) quieter. Test its five untested predictions on four rungs of
search depth against the shipped evaluator, decide whether "shape" is a real axis (anti-shape
control), and retune for the shipped agent `mcts:8192:heuristic:cp=0.02,pmin=2`.


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."; 2026-09-08 03:49 UTC: "From this point you'll have about 18 hours where you will be the only one using this computer. Run whatever long-lasting experiments you want". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Binary `<scratch>/f6/evalab-p25` built from a pristine `git archive` of `48c39bd` (board 0.8
  committed) plus new `liq` knob; `--eqcheck` 0e0 over 24,352 pairs; null +0.00.
  Landing verified on `evalab-p26`/`p27`/`p28` (row-identical).
- Agents: greedy:64 (800 blk), mcts:256 (400), mcts:256:cp=0.05 proxy (400), mcts:1024:cp=0.05
  (250–600), mcts:4096:cp=0.02 (150). Retry wrapper `<scratch>/f6/rq.sh` after jetsam killed 13 jobs (F40); recovered in `code/af25cc_012_rq.sh` with `drive.sh`, `q.sh` and the `w*.jobs` wave lists.
- Both framings for the landing: forward (new vs old field) and reverse (old vs new field).

## Decision rule
F34: a term "confirms" if it flips sign toward the predicted direction at depth. Landing rule:
individually significant deep at ≥400 blocks, free on both shallow agents (F35 precedent).

## Results
Prediction battery (F41), centred vs head, greedy:64 / mcts:256 / deep:

| variant | greedy:64 | mcts:256 | mcts:1024:cp=.05 |
|---|---|---|---|
| temple 1.0 | −0.59* | +0.16 | +1.33* |
| temple 1.2 | −0.13 | +0.19 | +1.35* (400) |
| board 0.9 | −0.21 | −0.09 | +0.48* (600) |
| board 1.0 | −1.00* | −0.70* | +0.93* |
| liq 1.3 | −0.32* | −0.19 | +0.52* |
| engine 1.3 / 0.7 | +0.11 / −0.34* | −0.13 / −0.09 | −0.41 / +0.11 |
| monu 0.0 | +0.07 | −0.05 | +0.24 |
| held 1.3 / 0.7 | −0.26* / −0.18 | −0.35* / −0.01 | −0.17 / −0.04 |
| starve 0.7 | −0.91* | −0.73* | −0.19 |
| ci 0.3 | −1.49* | −0.71* | +0.06 |

- Score: liquidation confirmed; monument sign only; held "hold not raise"; starvation and
  corn-income failed (corn-income slope backwards). Four terms flip sign with depth (temple, engine
  quieter; board, liquidation louder); four just fade.
- **Anti-shape control (F45/F45a, 400 deep blk)**: `board 0.9, temple 1.1` greedy −0.71*, mcts:256
  −0.09, deep **+1.67*** (win 0.318); mirror `board 0.7, temple 1.7` greedy −0.25, mcts:256 −0.62*,
  deep **−2.23*** (win 0.185; −2.44 at 250 blk). Additive in both regimes, opposite sign — not magnitude.
- Curves at depth (F45b/F46a): board deep peak ~1.0–1.1, greedy falls from 0.8; temple deep flat
  0.7–1.2 (+1.3 to +1.7), greedy cliff at 0.7 (−4.02*). Three-knob packages sub-additive deep.
- mcts:4096:cp=0.02 (F46): landing +1.05 [+0.44, +1.65]* (150 blk), anti-shape −2.18*. Sign holds;
  growth does not (22-block reading of +2.32 / −2.68 was thin).
- **Landing (F47)** `board 0.9, temple 1.2`:

| agent | forward (new vs old) | reverse (old vs new) |
|---|---|---|
| greedy:64 (800) | −0.30* | +0.35* |
| mcts:256 (400) | +0.03 | **+0.59*** (non-transitive) |
| mcts:1024:cp=0.05 (400) | **+1.71 [+1.34, +2.08]*** win 0.332 | −1.22* |
| mcts:4096:cp=0.02 (150) | +1.05* | −1.30* |

- 186 tests pass; test `evaluator_starvation_urgency_never_reaches_its_floor` added.

## Verdict
Landed `f81666d`: `BOARD_SCALE 0.8→0.9`, `TEMPLE_SCALE 1.4→1.2`. "Concrete vs projected" survives as a
classifier of which terms shallow and deep agents fight over, not as a predictor of direction on
every term. Not landed: `liq 1.3` (package fell to +0.95 deep), board 1.0/1.1 (shallow cost),
temple below 1.2, tempo 0.60, sn2 0.75, monument deletion.

## Next
- F49: add `pmin` to evalab (done in F50 session); explain the mcts:256 non-transitivity (open);
  `monument_outlook`/`URGENCY_FLOOR` deletable as code.
- Do not quote deep cells under ~150 blocks; `a9d3088`'s "effect grows with depth" (22 blocks) was
  corrected in F46.

## Sources
- `rs/docs/FINDINGS-eval.md` F38–F49 (session "the concrete-versus-projected hypothesis") and
  "retuning the evaluator for the agent that ships"; commits `a9d3088`, `f81666d`; `rs/docs/OVERNIGHT.md`
  (feature freeze 13:30, champion spec). Raw `<scratch>/f6/ab/w1_..w5_*` lost. Numbers certain as written.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: af25cc40062a4216b (09-09 00:09–14:27 UTC; landed f81666d). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
