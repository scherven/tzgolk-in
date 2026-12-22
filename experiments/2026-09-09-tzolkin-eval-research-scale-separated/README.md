---
id: 2026-09-09-tzolkin-eval-research-scale-separated
title: Evaluator — is research underpriced? RESEARCH_SCALE on three agents, uptake, uses-shape (F50–F60)
area: tzolkin
kind: arena
status: done
started: 2026-09-09 05:00
ended: 2026-09-09 13:58
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-eval.md F50–F60 and commit 941ca8b; landing text from F59, committed in checkpoint 2846dda; plus September session transcripts)
related: [2026-09-08-tzolkin-eval-promise-diagnostic, 2026-09-08-tzolkin-eval-knob-screen-research-corn, 2026-09-08-tzolkin-eval-concrete-vs-projected-shape]
---

## Question
The user watched the champion play: *"it never researches; research compounds, so it should get
more worth it the more you look ahead."* Is `RESEARCH_SCALE = 0.05` a measurement artefact of
`--promise` and of shallow agents, and does a deeper search want research priced higher?

## Setup
- Uncommitted code recovered verbatim into `code/` from the session transcripts: heredoc/Write-created scripts (prefixed by agent id and order) and `code/evalab_commands.txt` (every direct `evalab` invocation). Later in-place edits to those scripts are not reflected.
- Binaries `<scratch>/f7/evalab-r1..r5` from a pristine `git archive` of `0fd36d9` + `bin/evalab.rs`
  (row-identical to each other); `evalab-n1` on `9bfcb6e` after a mid-session rules fix.
- New tools: knobs `rdiv/rcap/rpow/rtop/rmonu` (shape and convexity of `uses`), `--uptake` (final
  and day-14 research levels per seat), `--pvar` on `--promise`/`--terms`, `mcts:N:cp=X:pmin=K`.
- Agents: greedy:64 800 blk, mcts:256 ~250, mcts:1024:cp=0.05 250 (some ~70–115). `--base head`
  so 0.05 is the null.
- Driver `drive.sh`/`q.sh`/`stop.sh`, `upsum.py`, wave `*.jobs`: all in `code/`.

## Decision rule
Land only what is positive on the agent that ships (deep tier), per F34g.

## Results
- F51: `--promise` circular for research (see promise-diagnostic record).
- F53: research sub-term is **0.090 of a 33.4-point estimate (0.27%)**.
- F52/F52b uptake (greedy, 300 blk): baseline 1.242 levels of 12, 1.9% of player-games max a
  track. `rs=1.0`: +2.10 levels (81% by day 14), maxed 0.328, **−4.33 [−4.86, −3.79]**; `rs=0.5`
  +0.63 levels, −1.00*.
- F54/F57 curve: greedy 0.0 +0.06, 0.15 +0.01, 0.25 −0.22*, 0.5 −0.85*, 0.75 −2.00*, 1.0 −4.28*;
  deep 0.0 +0.28, 0.15 −0.04, 0.5 −0.43, 0.75 −1.33*, 1.0 −1.01*. No positive cell on any agent;
  depth makes over-pricing cheaper, not research more wanted. F57a: deep agent researches 1.32
  levels vs greedy 1.24.
- F55 shape: tilt early `rpow=1.5` +0.00 vs tilt late `rpow=0.6` −0.00 (±0.09, 800 blk) — inert;
  `rtop` +0.01; `rmonu=0.4` −0.13*.
- F56/F56a: `tik5=1.5` +0.63* greedy, −0.04 mcts:256, +0.03 deep; `tik1=1.5` +0.25* / −0.27*;
  `tik=1.15` +0.20 / −0.54*.
- F58: replicated on rules-fixed engine `9bfcb6e` (rs=1.0 −4.19*; uptake baseline 1.311, Δ +2.10, −4.43*).

## Verdict
No constant moved. Research is not under-priced at any depth measured; the cut stands though the
diagnostic behind its doc comment was circular. Landed only comment rewrites in `eval.rs`, the test
`evaluator_prices_a_whole_research_row_at_about_two_and_a_half_points`, and the evalab tools.

## Next
- Causal follow-up without the evaluator: `rs/docs/FINDINGS-research-value.md` (other records under
  `tzolkin-research-`).
- Do not retry: raising `RESEARCH_SCALE`, reshaping `uses`, research convexity/monument credit,
  Tikal entry raises on greedy evidence.

## Sources
- `rs/docs/FINDINGS-eval.md` F50–F60; commit `941ca8b` (F51–F57 numbers), checkpoint `2846dda`
  (13:58, findings + in-flight work). End time inferred from that checkpoint. Raw `<scratch>/f7/*`
  lost. Numbers certain as written.
- Transcripts: `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-*.jsonl`: a610c89b7deabad6f (14:30–18:06 UTC). Scripts and command lines in `code/` are certain (verbatim). Raw result JSONL in the September scratchpad (`/private/tmp/claude-501/-Users-…/c022ad4d…/scratchpad/`) is gone, so numbers come from the findings doc only.
