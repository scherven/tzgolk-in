---
id: 2026-09-08-tzolkin-eval-gear-scale
title: Evaluator — GEAR_SCALE, HUNGRY_CORN, BOARD_SCALE 0.65 (landed 6afe5fc)
area: tzolkin
kind: arena
status: done
started: 2026-09-08 03:15
ended: 2026-09-08 06:20
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F26b–F30e, F32 "deep tier", F32a and commit 6afe5fc; plus September session transcripts)
related: [2026-09-08-tzolkin-eval-promise-diagnostic, 2026-09-08-tzolkin-eval-cancelling-pair-audit, 2026-09-08-tzolkin-eval-knob-screen-research-corn]
---

## Question
Following `--promise`'s `dead` column ("the table prices what a space hands over, never what it
charges"): do per-gear multipliers on the hand table help, does a hungry-player corn bonus help, and
does `BOARD_SCALE` need re-fitting on the reshaped table?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."; 2026-09-08 03:49 UTC: "From this point you'll have about 18 hours where you will be the only one using this computer. Run whatever long-lasting experiments you want". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Code: knobs `pal/yax/tik/uxm/chi`, `pneed`, `sn2`, `acap`, `ntop`, `chisub`, `mcts:N:cp=X` in
  `bin/evalab` (binaries `evalab-p14`..`p23`, rev `5318276` = docs on `d7b4e42`); landing in
  `6afe5fc` (`GEAR_SCALE`, `HUNGRY_CORN`, `BOARD_SCALE`), with tests
  `evaluator_scales_the_board_table_by_gear`, `evaluator_pays_more_for_corn_when_the_food_day_is_unpaid`.
- Agents: greedy:64 (800 blk), mcts:256 (400 blk), new deep tier `mcts:1024:cp=0.05` (250 blk),
  greedy:full (200 blk). Replication on disjoint seeds `--seed 4000000`.
- Five runners `run4.sh`..`run9.sh`, lock dirs + `.claim` sentinels: `run4.sh`, `chain*.sh`, `poll.sh`, `land*.py` in `code/`.

## Decision rule
MCTS tier required; after F29a: re-measure any multiplier against the base it will ship on and run
the cheap greedy agent too.

## Results
- Gear sweep (greedy 800): `pal` peak 1.5 (+0.64*, cliff at 2.5: −12.81); `chi` peak 0.7
  (+0.36*); `uxm` 0.6–0.85 plateau +1.8*; `yax` interior optimum; `tik` 1.15–1.4 +0.3–0.5.
- MCTS (F27, 400 blk): `chi=0.7` +0.38*; `pal=1.5` +0.11 (×2 replicates); **`uxm=0.7` −0.46***
  (sign split); `pal+chi` +0.56*. Greedy-fitted 4-gear joint +3.45 (win 0.365) would have shipped
  on greedy alone.
- Landing step 1 `GEAR_SCALE=[1.5,1,1,1,0.7]` vs pre-F28: greedy:64 +1.04*, mcts:256 +0.86*,
  deep +0.67* (250 blk; early +1.09 at 77 blk was noise), greedy:full +1.57*. Replicated +0.90* on seeds 4M.
- **F29a retraction**: `HUNGRY_CORN=1.0` landed 05:47, reverted 05:49 — on the `pal=1.5` base it is
  a 3x corn gear: greedy **−15.92 (win 0.023)** in 66 blocks, while mcts:256 read +1.02*/+1.41*.
- `pneed` re-sweep on new base: greedy plateau 0.25–0.40 ~+1.3, cliff by 0.5; mcts:256 monotone up.
- `BOARD_SCALE` on new table (mcts:256): 0.55 +0.56*, 0.65 +1.06*; `pneed=0.33` vs landed 0.25 −0.49* greedy.
- **Final landing (F30)** `GEAR_SCALE + HUNGRY_CORN 0.25 + BOARD_SCALE 0.65` vs pre-F29:
  greedy:64 +2.48 [+2.20, +2.76], mcts:256 +1.50 [+1.14, +1.85], deep +1.78 [+1.31, +2.24],
  greedy:full +4.57 [+3.97, +5.16]. Session vs F24 evaluator (corrected in F34b): greedy +3.23*, mcts:256 +1.89*.
- F32 deep tier: `chi=0.7` alone is +0.06 deep (ns) — gear correction matters for shallow agents.
  `chisub` (subtract points) ≈ `chi` scale. Not landed: `uxm`, `tik`, `sn2` (+0.57 greedy, −0.20 mcts), `uxm3`.
- 180 tests pass; `--eqcheck` 0e0 over 60,672 pairs.

## Verdict
Landed `6afe5fc`. The gain is real on all four agents but attribution between the three constants
depends on agent depth. Commit message's "+1.09 deep" and "`pneed=0.2` +1.62 deep" were early
readings; final are +0.67 and +0.70 (F30b/F30e).

## Next
- [2026-09-08-tzolkin-eval-cancelling-pair-audit] (is `BOARD_SCALE` still right; F34i shows
  `pal` and `HUNGRY_CORN` are one degree of freedom).
- Do not retry: per-gear `uxm`/`tik`/`yax` re-pricing on greedy evidence; `HUNGRY_CORN` swept alone.

## Sources
- `rs/docs/FINDINGS-eval.md` F26b–F30e, F32 ("The deep tier"), F32a, F34b; commit `6afe5fc`.
  Raw `<scratch>/f3/ab/{m_,m2_,t_,pn_,y_,yb_,q2_,q3_,z_}*` lost. Numbers certain as written.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a8475c00f6a2bb5cd (08:34–11:17 UTC). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
