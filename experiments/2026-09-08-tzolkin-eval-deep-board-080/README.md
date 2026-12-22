---
id: 2026-09-08-tzolkin-eval-deep-board-080
title: Evaluator — a deeper search wants a bigger board term (BOARD_SCALE 0.65→0.80, landed c949bcf)
area: tzolkin
kind: arena
status: done
started: 2026-09-08 06:40
ended: 2026-09-08 07:16
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F33b(deep), F34 hypothesis, F34c, F34k, F34l, F35, F36, F37, F37a and commits 305d0ac, c949bcf; plus September session transcripts)
related: [2026-09-08-tzolkin-eval-cancelling-pair-audit, 2026-09-08-tzolkin-eval-concrete-vs-projected-shape, 2026-09-08-tzolkin-mcts-cpuct-budget-ridge]
---

## Question
Every constant had been fitted on `greedy:64` and `mcts:256` (c_puct 2.0, ~1 turn of descent),
but the shipped champion is `mcts:8192:cp=0.02`. Does `board = 0.80` (null on both shallow agents)
help an agent that actually searches — and is that depth, or just a bigger spread in the prior?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."; 2026-09-08 03:49 UTC: "From this point you'll have about 18 hours where you will be the only one using this computer. Run whatever long-lasting experiments you want". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Binary `evalab-p23` (rev `6afe5fc`), `--ab board=0.8 --base head` (head = board 0.65).
- 2x2: {256, 1024 sims} x {c_puct 2.0, 0.05}; deep tier `mcts:1024:cp=0.05` to 227–249 blocks;
  replication on seeds 5,000,000; spread control `temple = 1.6`.
- Cost: greedy:64 0.09 s/blk, mcts:256 1.0 s, mcts:1024:cp=0.05 6.6 s, mcts:8192:cp=0.02 ~53 s (F27d).

## Decision rule
F34: land `board = 0.80` if the deep cell holds to 250 blocks (F30e: deep numbers under ~150 blocks halve).

## Results
| agent | c_puct | blocks | centred | win |
|---|---|---|---|---|
| greedy:64 | — | 400 | −0.03 [−0.44, +0.38] | 0.257 |
| mcts:256 | 2.0 | 400 | −0.03 [−0.39, +0.33] | 0.250 |
| mcts:256:cp=0.05 | 0.05 | 181 | +0.76 [+0.24, +1.28] * | — |
| mcts:1024 | 2.0 | 58 | +1.78 [+0.94, +2.62] * | — |
| mcts:1024:cp=0.05 | 0.05 | 227 | **+1.42 [+0.92, +1.93] *** | 0.317 |
| same, 249 blk (F34l) | | 249 | +1.47 [+1.00, +1.94] * | 0.320 |

- Seeds 5M replicate: +0.94 [−0.01, +1.88] (59 blk). `board=0.9` deep +2.28* (145 blk).
- Spread control `temple=1.6` deep: −0.95 [−2.00, +0.10] (62 blk) — opposite sign, so not magnitude.
- **F36 retraction**: the "`temple = 1.0` +2.13 deep" cell in the F34 hypothesis table was run on
  stale binary `evalab-p14` (pre-GEAR_SCALE); base-column difference −2.4 vs p23 proved it.

## Verdict
Controlling variable is depth of descent (either more sims or lower c_puct). Landed `c949bcf`
`BOARD_SCALE 0.65 → 0.80`: free on both shallow agents, +1.4 on the searching one. Later (F39) all
deep numbers here were shown to be on a search implementation that changed (`mcts.rs` FPU/pmin
between `6afe5fc` and `48c39bd`), so re-measured in the next record; the evaluator conclusion held.

## Next
- [2026-09-08-tzolkin-eval-concrete-vs-projected-shape] (tests the hypothesis, lands board 0.9/temple 1.2).
- `mcts:256:cp=0.05` is a cheap deep proxy reading ~half the deep effect; use at ≥400 blocks only (F48).
- Rule from F36/F39: check `evalab-pNN` rev against both `eval.rs` and `mcts.rs` before quoting a cell.

## Sources
- `rs/docs/FINDINGS-eval.md` F33b (deep, under 80 blk), F34 ("A deeper search wants…"), F34c,
  F34k, F34l, F35, F36, F37, F37a, F39; commits `305d0ac`, `c949bcf`. Raw `bd_*`, `bx_*`, `bd5_*`
  JSONL lost. Numbers certain as written.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: ae01ce444f2e6f686 (11:05–11:17 UTC; landed c949bcf); a8475c00f6a2bb5cd (F34c/F34k cells). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
