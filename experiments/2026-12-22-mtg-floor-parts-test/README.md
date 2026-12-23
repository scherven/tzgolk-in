---
id: 2026-12-22-mtg-floor-parts-test
title: Which parts of the floor help a net learn: floor, no floor, facts only, advice only, and groups left out (on phase)
area: mtg
kind: test
status: stopped
started: 2026-12-22 23:10
ended: 2026-12-23 00:23
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-model-small-tests, 2026-12-22-mtg-floor-combat-advice, 2026-12-22-mtg-floor-target-and-land-search, 2026-12-22-mtg-floor-open-measures]
---

## Question
The user, 2026-12-22 evening: "i'd like the four-arm test to run tonight, on ak. make sure it can distinguish what parts of the
floor help as well. in the morning please have a report on how much of the floor we can use, if any".
Does a net learn more with the floor than without it in equal machine time, and which parts carry that: the facts (bans and
forced plays), the advice, or particular groups of advice?

**Not on Antikythera.** The session doing the engine switch answered at 23:05 that the Antikythera player isn't ready to copy:
its floor's look-ahead is still being proved, the puzzles and the comparison of both floors haven't passed, and the Mac's
checkouts aren't in a state to commit. A floor test there tonight would measure the port. So this runs on phase, like
`2026-12-22-mtg-model-small-tests`, whose verdict says the questions don't depend on the engine. To repeat on Antikythera.

## Setup
- Job `fp-lab` on the PC (trainctl), runs `fp-*`; queue written by `code/make_queue.py`. Program: phase's `mtg-play` built from
  eac6586 (all of tonight's advice), pinned in the job's `bin/`. `MTG_FLOOR_QUICK=2`.
- Recipe: arm A of `mtg/tools/model_tests.py`, from random weights, 40 updates of 1,000 games (the earlier plan had 60;
  40 so that eight runs fit in the night). Arms:

| arm | seeds | what |
|---|---|---|
| A | 2 | the whole floor (mode 4) |
| B | 2 | no floor (mode 1), equal machine time: 150 updates (a floor update took 73 s tonight, a no-floor one 19 s) |
| F | 2 | facts only: `MTG_FLOOR_OFF` = all advice |
| V | 2 | advice only: the five fact rules off (does_nothing, loses_now, wins_now, lethal_attack, survive) |
| N | 1 | the floor without tonight's five (free_block, free_attack, lost_attacker, needless_chump, small_target) |
| L | 1 | without land, land_first, land_colour |
| O | 1 | without play_first, mulligan, keep |
| T | 1 | without idle_step, unused_mana, harmful, swing_back |

  Order: A1 B1 F1 V1, A2 B2 F2 V2, then N L O T. What isn't done by morning is reported as not done.
  The arms C and D of the earlier four-arm test (how the update is made) are left out: they don't bear on the user's question
  for the morning and the night doesn't hold them. The five fact names also cover their uncertain forms, which are advice.
- Matches: a match is one process with one `MTG_FLOOR_OFF`, so an arm with rules off can't meet A. Every arm plays **B of its
  seed** (2,000 deals, both seats; B never asks the floor) and the heuristic bot (500 deals), under its own switches.
  `Bfloor`: B's net given the floor at play time, against itself without (1,000 deals).
- Also in this queue, first: the two matches of `2026-12-22-mtg-attack-sets` that failed earlier.
- A miniature (`fpdry-*`, 2 updates of 32 games) ran every kind of step; in arm F only fact-named hints appear in the inputs.

## Decision rule
Set before the start.
- **The floor helps learning** if A beats B by more than 2 standard errors pooled over both seeds and is ahead in both.
  If B beats A by that rule, the floor hurts and its place in training is rethought before any long run.
- **Parts.** For F and V, the win rate against B (pooled over seeds) is compared with A's. A part "carries the gain" if it beats
  B by the rule above; two arms differ if their pooled rates against B differ by more than 2 s.e. of the difference.
- N, L, O, T have one seed: indications only. Today's same-recipe seeds differed by about 0.03, so only a gap from A of 0.06
  or more is called a sign, and none decides anything alone.
- Next to every verdict: the share of games cut off in training and drawn in the match. Parity above 1e-3 makes an arm invalid.
- `Bfloor`, the heuristic matches and the per-reason counts ("taken") are for information.

## Results
Stopped at 00:23 on 2026-12-23, before any comparison: the user asked for the test on Antikythera, and the corrected player
arrived. Played until then: `fp-a1` whole (40 updates, 89 s an update), `fp-b1` to update 35 of 150 (19 s an update). No
match between arms was played. The job's results folder also holds the two attack-menu matches of
`2026-12-22-mtg-attack-sets`.

## Verdict
None. The question is answered on Antikythera in `2026-12-23-mtg-floor-parts-test-aky`.

## Next
Nothing planned on phase. The job is kept and would go on with `trainctl.py start fp-lab`.

## Sources
