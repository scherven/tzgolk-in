---
id: 2026-09-07-tzolkin-eval-tempo-per-round
title: Evaluator — charge a worker per round it rides (TEMPO_PER_ROUND sweep)
area: tzolkin
kind: test
status: done
started: 2026-09-07
ended: 2026-09-07 15:13
machine: mac
asked_by: user
recorded: reconstructed (from commit c0700f1 message and later FINDINGS-eval references; see Sources; plus September session transcripts)
related: [2026-09-07-tzolkin-eval-salvaged-table-and-av-sweeps, 2026-09-08-tzolkin-eval-cancelling-pair-audit]
---

## Question
`board_position` valued a standing worker at "the best space it can reach" times a flat 0.85,
however many rotations away that space was (a worker on Chichen 1 was priced at the 13-point
space nine rotations off). Does charging a per-space-ridden tempo instead help, and at what rate?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers.". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Code: commit `c0700f1` (`rs/src/eval.rs`; also names the inline magic numbers `BUILDING_VALUE`,
  `RESEARCH_SCALE`, `MONUMENT_SHARE`, `TEMPLE_NEAR/FAR`, `TEMPLE_CLIMB`, `BLOCK_BREADTH`,
  `TILE_PREMIUM` and adds `eval::components()`). Pre-`evalab` harness (rotation blocks,
  paired on seed against a frozen baseline).
- Agent: `heuristic:32` (one-ply greedy) against the frozen `cbb61a2` evaluator (per
  `FINDINGS-eval.md` F33 table).
- Scale: structural change 500 rotation blocks; five-value `TEMPO_PER_ROUND` sweep at 3000 blocks a value.
- Same commit moved `ACTION_VALUE` 2.4 -> 0.4 (with a `* 0.5` dropped at the use site) on a
  reasoned argument, no sweep.

## Decision rule
none recorded.

## Results
- Tempo-per-space instead of flat 0.85: **+2.02 centred [+1.21, +2.83]**, 500 blocks.
- `TEMPO_PER_ROUND` = **0.52**, unimodal over five values at 3000 blocks each, every alternative
  losing by more than its interval (quadratic vertex 0.512 per the doc comment quoted in F33b).
- An earlier 300-block sweep put the peak at 0.45; the same seeds reversed it at 600 blocks
  (multiple-looks hazard).

## Verdict
Landed (`c0700f1`). Structural, not a constant: no tuning of the 0.85 would have found it.
`ACTION_VALUE` was flagged for re-verification jointly with tempo, since the harness had a race
when it landed.

## Next
- `ACTION_VALUE` x tempo joint sweep: [2026-09-07-tzolkin-eval-salvaged-table-and-av-sweeps] (S3).
- Re-swept later on the reshaped evaluator: the greedy peak moved to ~0.60 but the search agents
  want 0.52 or lower (F21a, F25, F34g, F46b) — see [2026-09-08-tzolkin-eval-cancelling-pair-audit].
  Do not re-sweep tempo on `greedy:64` alone.

## Sources
- `git show c0700f1` (message carries all numbers). `rs/docs/FINDINGS-eval.md` F33 table and
  F33b ("taken against the frozen cbb61a2 evaluator with `heuristic:32`").
- Raw data are not recoverable (scratchpad gone); the sweep scripts are in `code/`. Confidence: numbers certain (commit), harness details inferred.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a5aeda26ce411a023 (17:34–18:06 UTC); ac51170af3d8284f3 (18:07–18:49 UTC); ac682faa8e5b6c648 (18:51–19:23 UTC; committed c0700f1). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
