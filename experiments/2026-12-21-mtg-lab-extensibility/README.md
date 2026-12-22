---
id: 2026-12-21-mtg-lab-extensibility
title: How extensible is the pipeline? Options our agents never get, c08 carried to DSK, the heuristic-score crutch (bridge2 study 07)
area: mtg
kind: test
status: stopped
started: 2026-12-21 18:06
ended: 2026-12-22 00:29
machine: mac
asked_by: user
recorded: live (begun by another session from the queue logs, kept by the study's own agent since 21:17)
related: [2026-12-21-mtg-multi-set-repairs, 2026-12-21-mtg-lab-net-study-combat, 2026-12-21-mtg-lab-forensics-games]
---

## Question
"how extensible is this and how extensible can we make it?" (user, 2026-12-21 18:06 local, session c33f5133). Concretely: which
options does our cut-down action list never offer; how much of c08's FDN skill carries to a set it never saw (DSK, KTK); what in the
nets is tied to one card list; which sets run today. Decides whether the next run goes multi-set and what must change first.

## Setup
- Code: `mtg/tools/{option_audit,distil,net_to_set,set_check,multi_set}.py` at commit 9cbb2da (the copies of the first two in `code/`
  are the same but for a line on top). One-off scripts and their input specs `q0/qa/qb/qk/ca/cb/c1-c3/multi-*.json`: `code/ext/`, as
  run. `finish.sh` there carries on once the queued steps are done. Binaries: `mtg/data.nosync/heur-lab/bin/{mtg8,mtg-play7}`.
- The scripts read their inputs from `/private/tmp/claude-501/s/742755005323/scratchpad/ext/`, which may be gone. To make them again:
  nets with `net_to_set.py`; the lists and tables of a set with `mtg-play cards`, `spec` and `entities` under `MTG_FORMAT=set:CODE`; decks
  with `mtg run --agents heuristic*8` and `decks_from_rooms.py`.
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
  514 of 552 cut lists are combat. Same picture for c08, DSK, KTK. phase uses attacks or blocks that are not on our list in 67% of its
  FDN games, 66% on DSK and 52% on KTK.
- Actions that don't say which card they are about, per 100 games: FDN 2 +-1, DSK 1,203 +-204, KTK 1,627 +-314.
- Where the 0.10 between FDN and DSK goes (paired by deal): 0.051 [0.012, 0.091] has nothing to do with cards, 0.026 [0.000, 0.052] is
  the missing rows per card, 0.026 [-0.017, 0.068] is text that helps less.
- The text path dies in training: c08 has 2 of 256 text units active per card; the drafter 0.6 (171 of 287 cards none).
- Without the heuristic's score c08 makes the same choice in 79% +-1 of 12,000 FDN decisions, in blocks only 60% +-4.
- 172 of 179 sets load (`results/coverage.json`). 7,200 stored heuristic games each on DSK and KTK: none stuck. Refused actions per
  100 games: FDN 50.9 +-8.7, DSK 43.7 +-4.5, KTK 3.2 +-3.1. phase's own AI gets stuck in 516 of its 7,200 KTK games (7.2%).
- **Corrected 22:45:** the report said that a player's own face-down cards are unknown to its net (1.3% of cards seen). That was wrong:
  the number came from room files, which leave those names empty, and the net does get the name.
- **Found later:** on DSK the library that the inputs deduce is wrong at 9.0% +-1.6 of the decisions (600 stored games), because a
  drawn Room still counts as in the library. The card table has the rules text of only the first half of two-part cards.
- Queue stopped on 2026-12-22 at 00:29 on the user's word; unfinished steps wait in their queues and resume from their files.

## Verdict
Test A: middle band (0.669) - start new sets from the carried net, and train the text path to stand alone. Test B: rows matter
little (0.026 +-0.026; inside the 0.03 of the rule, but only just, since the interval reaches 0.052). Test C: general play was learned (0.544 above 0.50). Test K: c08 leans on the heuristic's
score (falls to 0.48/0.41) - every new kind of option needs a score. All in the cut-down combat game, so it says how that game's
play transfers. Drafter transfer, students, phase:hard on DSK and the set check: pending.

## Next
**Dropped on 2026-12-22.** The user replaced the joint draft, build and play plan with "play first, alone": a floor of basic rules, and the net only at
decisions that matter. The waiting steps (games of the six student nets, phase options, Duskmourn, draft and speed tests) test the old net or plan and were taken out of the queue (kept in `dropped-*` next to it).

Queued steps listed in Setup; both lanes were paused at 21:49. The combat cut led to commit `8f6bbd0` (combat declared one creature at
a time). The errors that would hit a second set are being mended in `2026-12-21-mtg-multi-set-repairs`. For the next run, from the draft
report: a text encoder that can't die (layer norm + GELU), several sets per iteration, rows per card hidden part of the time.

## Sources
- Certain: `mtg/data.nosync/lab/queue/{cpu,gpu}/*-ext-*` step JSON and logs (`.done` for the five finished steps).
- Rules and the numbers that no queue step printed (KTK, text units, Test K by kind, phase's attacks and blocks): sections 1 to 7 and the
  appendix of `mtg/research/bridge2/07-extensibility.md`, by the scripts in `code/ext/`.
- The scripts in `code/ext/` are the ones that ran (compared with the originals at 22:50: only the line on top is new).
