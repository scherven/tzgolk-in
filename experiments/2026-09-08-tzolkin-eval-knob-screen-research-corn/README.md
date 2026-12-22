---
id: 2026-09-08-tzolkin-eval-knob-screen-research-corn
title: Evaluator — 29-knob screen, RESEARCH_SCALE and corn income (landed d7b4e42)
area: tzolkin
kind: arena
status: done
started: 2026-09-08 00:20
ended: 2026-09-08 03:15
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F17–F25 and commit d7b4e42; plus September session transcripts)
related: [2026-09-07-tzolkin-eval-term-repricing, 2026-09-08-tzolkin-eval-promise-diagnostic, 2026-09-08-tzolkin-eval-gear-scale]
---

## Question
After the term re-pricing, which of the evaluator's remaining constants are mis-priced? Is the F3
mid-turn hump still a target? Are `held_premium`/`starvation_risk` constants right?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."; 2026-09-08 03:49 UTC: "From this point you'll have about 18 hours where you will be the only one using this computer. Run whatever long-lasting experiments you want". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Code: `bin/evalab` knobs `tnear, tfar, thalf, climb, ceiling/noceiling, reach, handv, rs, calib,
  cp, bp, bb, sp, tp, ci, mgate, init, lc, urg, ufl, fs` and `--midturn --vars`, mode split,
  `--promise` — committed in `d7b4e42`. Pinned binaries `<scratch>/f3/evalab-p2`..`p9`, `p13`.
- Screen: 300 blocks greedy:64 vs committed evaluator; survivors on mcts:256 at 150 then 400
  blocks; F22/F22a held-premium mix on base `rs=0.05`; F23 both agents 400 blocks.
- Landing measured on `evalab-p9` vs `94d85f3`'s evaluator; post-landing wave (F25) on `evalab-p13`
  at 400 blocks both agents.
- Platform checks: null knobs read +0.00; base-column spread ≤0.31 within waves.

## Decision rule
Nothing lands on greedy evidence alone (F13/F14 rule); every greedy survivor re-run on MCTS.

## Results
- F17: on the landed evaluator the mid-turn hump is gone (peak +2.31 → −1.27); `BOARD_SCALE` was
  −1.14 of the −1.46 drift swing; "hump" was place vs retrieve turns pooled. Drift is not a loss
  (smallest-|drift| variants are the worst players).
- F18 screen (greedy:64, 300 blk): `tempo=0.62` +1.03*; `BUILDING_VALUE=1.0` +0.34*; `ceiling`
  +0.08*; temple shape knobs, `reach` cap, `monument` scale all null or worse.
- F19b/F20 `RESEARCH_SCALE` (greedy): 0.0 +1.60, 0.10 +1.65, 0.25 +1.29, 0.50 null, 0.75 −3.40,
  1.0 −8.81, 1.5 −15.30; additive with tempo/bv/ceiling (+3.05 for all four).
- F21/F21a (mcts:256, 400 blk): `tempo=0.62` **+0.02** (dead); `rs=0.10` +1.00*, `rs=0.0` +1.30*;
  `ceiling` +0.12*; `bv` +0.19 (ns).
- F22/F22a held-premium mix (greedy, base rs=0.05): `CORN_PREMIUM` peak 0.50 (+1.90),
  `BLOCK_PREMIUM` 0.15 (+0.94), `CORN_INCOME_PER_ROUND` monotone to 0.0 (+2.15); substitutes;
  `SKULL_PREMIUM 2.2` interior optimum; initiative bonus exactly 0 on greedy.
- F23 (400 blk both agents): `rs=0.05,ci=0.0` **+4.01 greedy / +2.25 mcts**; `cp=0.5`/`bp=0.15`
  greedy artefacts (worse on top of ci=0); `init=2.0` −0.72* mcts. F23a: rest of `starvation_risk` at optimum.
- **Landing (F24)** vs `94d85f3` evaluator: greedy:64 800 blk +3.98 [+3.66, +4.30] (win 0.348);
  greedy:full 200 +4.24 [+3.51, +4.97]; mcts:256 800 +2.16 [+1.84, +2.48]; mcts:1024 200
  +1.37 [+0.73, +2.00]. 177 tests pass.
- F25 post-landing wave (400 blk): `bv=1.0` flipped sign (−0.29* greedy); `fs` at optimum;
  `rs` 0.05 now interior on MCTS (0.0 −0.19*, 0.15 −0.22*); `tempo=0.62` +0.70* greedy / **−0.31* mcts**.

## Verdict
Landed `d7b4e42`: `RESEARCH_SCALE 0.5→0.05`, `CORN_INCOME_PER_ROUND 1.9→0.0`, temple climb stops at
`temple_ceiling`. Not landed: tempo 0.62, corn/block premiums, `BUILDING_VALUE`, initiative bonus,
flat hand credit, calibrated table, distance-aware temple discount, reach cap.

## Next
- [2026-09-08-tzolkin-eval-promise-diagnostic] and [2026-09-08-tzolkin-eval-gear-scale].
- Do not retry without a new reason: `TEMPO_PER_ROUND` up on greedy evidence (dead 4 times),
  `CORN_PREMIUM`/`BLOCK_PREMIUM`, initiative bonus, hand-worker credit, `BUILDING_VALUE` up.
- `RESEARCH_SCALE` re-examined at depth on user request: [2026-09-09-tzolkin-eval-research-scale-separated].

## Sources
- `rs/docs/FINDINGS-eval.md` F17–F25 (F25 salvaged from a run killed by usage limit ~03:15);
  commit `d7b4e42`. Raw `<scratch>/f3/ab/*`, `mid0-2.txt` lost; runner `run.sh` and evalab command lines in `code/`. Numbers certain as written.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a670bd1c9a281b643 (04:50–07:02 UTC). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
