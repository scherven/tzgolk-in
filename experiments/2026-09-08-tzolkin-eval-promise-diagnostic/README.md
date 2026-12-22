---
id: 2026-09-08-tzolkin-eval-promise-diagnostic
title: Evaluator — `--promise` calibration of the space table (four kills, and circular for research)
area: tzolkin
kind: probe
status: done
started: 2026-09-08 01:00
ended: 2026-09-09 11:10
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F19, F19a, F26–F26e, F27c, F51, and commits d7b4e42, 6afe5fc, 941ca8b; plus September session transcripts)
related: [2026-09-08-tzolkin-eval-knob-screen-research-corn, 2026-09-08-tzolkin-eval-gear-scale, 2026-09-09-tzolkin-eval-research-scale-separated, 2026-09-07-tzolkin-eval-salvaged-table-and-av-sweeps]
---

## Question
Can the space table be calibrated from the evaluator's own accounting — what `board_position`
*promises* a standing worker vs what taking its action *delivers* to the estimate — and does the
diagnostic locate mis-priced terms?


User request (main session `c022ad4d…`, 2026-09-07 14:52 UTC): "start an agent looking at other options to strength the AI. also start an agent looking into the current heuristic and have it suggest improvements"; 18:02 UTC: "just emphasize that structural improvements to the heuristic are a focus, not only improvements to the current numbers."; 2026-09-08 03:49 UTC: "From this point you'll have about 18 hours where you will be the only one using this computer. Run whatever long-lasting experiments you want". The specific question below came from the orchestrating session's brief to the subagent.

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Code: `evalab --promise` (added in `d7b4e42`), `dead` column (`6afe5fc`), `--pvar` (run the walk
  under another evaluator; F50 session, documented in `941ca8b`). `Space::Calib` knob `calib=alpha`,
  per-gear knobs `pal/yax/tik/uxm/chi`, `tik1`, `uxm3`.
- Corpora: F19 53,704 standing workers / 29,960 roots (pre-F24); F26 50,793 workers (post-F24,
  `evalab-p13`); F51 8,126 workers / 4,000 roots at `rs` ∈ {0.05, 0.15, 0.5, 1.0} (`evalab-r2`).
- Arena checks: greedy:64 300–800 blocks; mcts:256 400 blocks for gear knobs.

## Decision rule
none set; after F13 the standing rule was "no landing without an MCTS tier".

## Results
- F19: overall promise 1.835 vs delivery 2.740 (ratio 1.49). Resource/temple spaces want ~3x,
  Chichen ~1.2x; outliers Tikal 1 r=0.30, Tikal 5 r=5.19.
- F19a `calib` (re-rank table toward delivery, greedy 300 blk): alpha 0.25/0.5/0.75/1.0 =
  −2.91/−3.97/−5.76/−6.23, all *. Maximally self-consistent table is 6.2 pts worse.
- F19b: the research outlier led to `RESEARCH_SCALE` 0.5→0.05 (arena sweep, landed in `d7b4e42`).
- F26: post-F24 ratio 1.62; want/table per gear Pal 4.18, Yax 3.27, Uxm 3.08, Tik 2.03, Chi 1.52.
  Full promise-derived tilt `pal=1.79,yax=1.40,tik=0.87,uxm=1.32,chi=0.65`: **−8.45, win 0.018**
  (fourth kill after `derived` −27.9, `defer` +0.14, `calib` −6.2).
- F26a: Tikal 1 promises 2.00, delivers 0.017; `tik1` 0.25–0.75 all +0.02 (unreachable through
  board_position's max).
- F26d `dead` column: Tikal 1 0.99, Chichen ~0.55, Uxmal 1 0.57; Palenque/Yaxchilan ~0.00 —
  interpreted as "the table prices payout, never cost" → `GEAR_SCALE` (see gear-scale record).
- F26e: `--promise` had the **sign wrong on Uxmal** (uxm=0.85 +1.75 greedy, but −0.46* on mcts:256).
- F27c: the `dead`-column rule tested on Uxmal 3: +1.22 greedy, −0.40 mcts — rule too weak.
- **F51 (circularity)**: varying only `RESEARCH_SCALE`, Tikal 1 promise stays 3.105 while delivery
  goes 0.014 → 0.021 → 0.301 → 1.330 (95x) and `dead` 0.99 → 0.23. The diagnostic that pointed at
  research was reading `RESEARCH_SCALE` back to itself. Overall ratio on shipped evaluator 1.043;
  under-priced spaces are gear tops (Tikal 5 promises 4.21, delivers 8.80).

## Verdict
`--promise` is a *finder*, never a fitter: four independent attempts to make the table agree with
delivery all lose (up to −8.45, win 0.018), and it got Uxmal's sign wrong. For delayed-payoff terms
it is circular (F51). The `RESEARCH_SCALE` cut survived anyway because it was decided by an arena
sweep, not the diagnostic.

## Next
- Do not retry: any table calibrated to delivery (`derived`, `defer`, `calib`, per-gear tilt).
- Use `--promise --pvar` to make a diagnostic reading falsifiable; read it for mechanism only.
- Tikal 5 raise (F56) tested in [2026-09-09-tzolkin-eval-research-scale-separated]: greedy-only.

## Sources
- `rs/docs/FINDINGS-eval.md` F19, F19a–c, F26–F26e, F27c, F51; commits `d7b4e42`, `6afe5fc`,
  `941ca8b` (message states the circularity numbers). Raw `promise2/3/5.txt`,
  `<scratch>/f7/diag/promise_*.txt` lost; F51's `promise.sh` in `code/`. Numbers certain as written.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a670bd1c9a281b643 (F19); a8475c00f6a2bb5cd (F26; its chain*.sh are in the gear-scale record); a610c89b7deabad6f (F51; promise.sh copied here). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
