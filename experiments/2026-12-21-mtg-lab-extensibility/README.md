---
id: 2026-12-21-mtg-lab-extensibility
title: How extensible is the pipeline? Options our agents never get, c08 carried to DSK, the heuristic-score crutch (bridge2 study 07)
area: mtg
kind: test
status: running
started: 2026-12-21 19:53
ended:
machine: mac
asked_by: user
recorded: reconstructed (lab queue steps and logs, mtg/research/bridge2/07-extensibility.md draft, the agent's scratch scripts; see Sources)
related: [2026-12-21-mtg-lab-net-study-combat, 2026-12-21-mtg-lab-forensics-games]
---

## Question
"how extensible is this and how extensible can we make it?" (user, 2026-12-21 18:06 local, session c33f5133). Concretely: which
options does our cut-down action list never offer; how much of c08's FDN skill carries to a set it never saw (DSK, KTK); what in the
nets is tied to one card list; which sets run today. Decides whether the next run goes multi-set and what must change first.

## Setup
- Code (uncommitted when recorded; snapshots in `code/`): `mtg/tools/option_audit.py`, `mtg/tools/distil.py`, and the agent's
  scripts `arenas.py`, `cells.py`, `bench_lists.py`, `draft_scorer.py`, `speed.sh` + the other `ext/*.py` with their input specs
  `q0/qa/qb/qk/ca/cb/c1-c3/multi-*.json` (copied to `code/ext/` from `/private/tmp/claude-501/s/742755005323/scratchpad/ext/`;
  a partial copy also sits in `mtg/data.nosync/lab/ext/`). Also used, owned by the coverage records: `mtg/tools/net_to_set.py`,
  `set_check.py`, `multi_set.py`.
- Queue steps (`code/queue-steps/`). Done: `cpu/044-ext-options-heur`, `045-ext-options-c08` (50 rooms = 600 games per column,
  FDN/DSK/KTK, cut-list counts), `045-ext-zeroshot-0` (q0), `045-ext-controls-a` (qa), `045-ext-noheur` (qk) (800 games per row =
  400 deals x 2 seats vs the heuristic bot, heuristic-drafted decks). Queued: `045-ext-options-phase-{fdn,dsk}`, `046-ext-controls-b`,
  `046-ext-draft-a`, `048-ext-draft-b`, `049-ext-setcheck`, `050-ext-phase-dsk`, `052-ext-multi-speed`; GPU `046-ext-student-{keep,
  keep-noheur,none}`, `047-ext-student-{half-norm,none-norm}`, `048-ext-student-half`, `048-ext-bench-lists`, `048-ext-draft-scorer`.
- Baselines: heuristic bot; gae08 (Test C); phase:hard in Test H (queued, phase's AI as the baseline arm).

## Decision rule
Fixed before each run (07-extensibility.md appendix), main ones:
- Test A (c08 carried to DSK vs heuristic): >= 0.70 text path nearly enough, go multi-set now; 0.55-0.70 partial transfer, start new
  sets from the carried net and train a text path that stands alone; <= 0.50 nothing transfers beyond copying the heuristic score.
- Test B (FDN with all cards "forgotten"): within 0.03 of c08 => per-card rows can go.
- Test C (carried c08 vs carried gae08 on DSK): interval above 0.50 => general play was learned.
- Test K (c08 with the heuristic score input replaced by its mean): <= 0.55 => every new option needs a score or the next net trains without it.
- Tests D-I (drafter transfer, set check thresholds: refusals > 5x FDN or time > 2x FDN; text-only students F/G; phase:hard H; drafter-as-numbers I): see appendix.

## Results
Verbatim logs in `results/`. Arena rows (win vs heuristic bot, 800 games each):

| Net | FDN (home) | DSK (carried) |
|---|---|---|
| c08 | **0.771 +-0.026** | **0.669 +-0.029** |
| every card new: average row, own text | 0.745 +-0.027 | (same) |
| every card new: zero row, own text | - | 0.672 +-0.028 |
| own rows, no text | 0.749 +-0.027 | - |
| no card knowledge | 0.676 +-0.027 | 0.626 +-0.029 |
| no heuristic score (Test K) | **0.480 +-0.031** | **0.411 +-0.031** |
| c08 vs gae08 | - | 0.544 +-0.028 |

- Cut option lists per 100 FDN games (heuristic self-play): attack 284 +-21, block 230 +-18, surveil 24, damage splits 6, piles 4;
  514 of 552 cut lists are combat. Same picture for c08, DSK, KTK.
- The text path dies in training: c08 has 2 of 256 text units active per card; the drafter 0.6 (171 of 287 cards none).

## Verdict
Test A: middle band (0.669) - start new sets from the carried net, and train the text path to stand alone. Test B: rows matter
little (0.026 +-0.026, just inside 0.03). Test C: general play was learned (0.544 above 0.50). Test K: c08 leans on the heuristic's
score (falls to 0.48/0.41) - every new kind of option needs a score. All in the cut-down combat game, so it says how that game's
play transfers. Drafter transfer, students, phase:hard on DSK and the set check: pending.

## Next
Queued steps listed in Setup. The combat cut led to commit `8f6bbd0` (combat declared one creature at a time). Next-run implication
from the draft report: text encoder that can't die (layer norm + GELU), several sets per iteration, hide per-card rows part of the time.

## Sources
- Certain: `mtg/data.nosync/lab/queue/{cpu,gpu}/*-ext-*` step JSON and logs (`.done` for the five finished steps).
- Rules and the non-queue numbers (KTK, text units, Test K by kind): `mtg/research/bridge2/07-extensibility.md` (untracked draft, 20:49).
- Script snapshots taken ~21:00 local from the live scratchpad of session 742755005323 (the bridge2 extensibility agent); they may differ
  slightly from the version each step ran.
