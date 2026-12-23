---
id: 2026-12-22-mtg-attack-sets
title: Does a net learn better when it can pick a whole attack instead of one creature at a time?
area: mtg
kind: run
status: running
started: 2026-12-22 21:20
ended: 
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-credit-attack-declaration, 2026-12-22-mtg-credit-by-kind-keep, 2026-12-22-mtg-credit-lambda-ab]
---

## Question
Attack steps carry a large part of an update's real signal, but one creature's step explains under 1% of how the position's
value moves, while a whole declaration is readable (`2026-12-22-mtg-credit-attack-declaration`). If the seat first sees a short
menu of whole attacks, each with what the rules make of it, does training from random weights reach a stronger net?
(The user, 2026-12-22, on offering complete declarations as options: "okay try that yeah".)

## Setup
- Code: a new seat mode 5 (`combat::SETS`) in `mtg/ai/src/combat.rs` and `play.rs`. As mode 1 (steps, no floor), except that an
  attack with two or more creatures to ask about opens with one decision: "one at a time" (then the steps as before, so every
  declaration stays reachable), nobody, everybody, only creatures nothing can block, only creatures no blocker kills, only
  creatures no blocker kills for free, and everybody less the best blockers until the counter-attack no longer kills. Duplicates
  are dropped. Each option's row holds the whole attack's numbers (damage open and at the defender's best, lethal or not, what
  stays home, the counter-attack, attackers at risk). Blocks are unchanged. No change to the spec: nets stay interchangeable.
- Arms: `as-sets-s1`, `as-sets-s2`: the recipe of `2026-12-22-mtg-credit-lambda-ab`'s base arm with `--mode 5`, seeds 1 and 2.
  Base: that record's `cl-g85-s1`, `cl-g85-s2` (mode 1, same recipe; mode 1's code path is untouched).
- Matches: averaged nets at update 100, each in its own mode (`^5` against `^1`), 2,000 deals a seed, new binary for both.
- trainctl job `sets-lab`.

## Decision rule
Set before the build. Better if the two seeds pooled beat base by more than 2 standard errors and it is ahead in both seeds;
worse the same way round; otherwise no clear difference. Also reported, no rule: how often the menu's sets are picked against
"one at a time", attackers sent per game, score against the heuristic bot.
Warning signs that void a win: the net always picking one menu slot (certainty near 0 at attack decisions by update 30).

## Results
**22:47: both matches failed at once** (the job's `results/` folder did not exist; the queue marked them done). No games
were played. Folder made and the two matches queued again as `201` and `202`, behind the floor run of
`2026-12-22-mtg-floor-open-measures`, which had already started.


## Verdict

## Next

## Sources
