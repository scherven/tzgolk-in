---
id: 2026-12-23-mtg-floor-parts-test-aky
title: Which parts of the floor help a net learn, on Antikythera (provisional)
area: mtg
kind: test
status: done
started: 2026-12-23 00:30
ended: 2026-12-23 11:18
machine: pc
asked_by: user
recorded: live
related: [2026-12-22-mtg-floor-parts-test, 2026-12-22-mtg-engine-switch, 2026-12-22-mtg-model-small-tests]
---

## Question
The same as `2026-12-22-mtg-floor-parts-test`, on the Antikythera player, as the user first asked ("i'd like the four-arm test to
run tonight, on ak. make sure it can distinguish what parts of the floor help as well"): does a net learn more with the floor than
without it in equal machine time, and which parts carry that?

**Provisional.** The session doing the engine switch sent the corrected player at about 00:20 and relayed that the user wants the
PC to run this on it tonight. Still open on the Mac: the whole-game comparison with phase, 100,000 games, and two clean rules
rounds. A fault found there can void these results. Nets and matches of the two engines are never mixed. The long run is not
part of this.

## Setup
- Program: `aky-play` from main 743afc14, Antikythera a238c266 (`tzgolk/layer`), pinned in the job's `bin/`. Its
  `check sound --games 200 --seed 1 --threads 2` gives hash 5edfaab2b8663cab here, the Mac's. The floor always uses the whole
  look-ahead here. The PC's trainctl server was restarted at 00:24 for this (it now reports antikythera@a238c266).
- The phase test (`fp-lab`) was paused for it at 00:23 with A1 done and B1 at update 35 of 150; nothing of it is deleted.
- Speed pilot (`fqpilot-*`, 1,000 games an update): with the floor 7.8 s an update (5.5 s of games, 2.4 s of learning), without
  5.6 s. Ratio 1.4, against 3.8 on phase. No game cut off.
- Job `fq-lab`, runs `fq-*`, queue from `code/make_queue.py`. Recipe: arm A of `mtg/tools/model_tests.py`, from random weights,
  **120 updates of 1,000 games**, three seeds of every arm:

| arm | what |
|---|---|
| A | the whole floor (mode 4) |
| B | no floor (mode 1), equal machine time: 170 updates |
| F | facts only: all advice switched off (`MTG_FLOOR_OFF`) |
| V | advice only: does_nothing, loses_now, wins_now, lethal_attack, survive off |
| N | without free_block, free_attack, lost_attacker, needless_chump, small_target (written 2026-12-22) |
| L | without land, land_first, land_colour |
| O | without play_first, mulligan, keep |
| T | without idle_step, unused_mana, harmful, swing_back |

  Order: A B F V of seed 1, 2, 3, then N L O T of seed 1, 2, 3. About 16 minutes a run: 6.5 hours in all.
- Matches as on phase: every arm against B of its seed under its own switches (2,000 deals, both seats) and against the
  heuristic bot (500 deals); `Bfloor`: B's net with the floor at play time against itself without (1,000 deals).

## Decision rule
Set before the start. The rule of the phase record, with three seeds:
- **The floor helps learning** if A beats B by more than 2 standard errors pooled over the seeds and is ahead in every seed.
  If B beats A by that rule, the floor hurts, and its place in training is rethought before any long run.
- **A part matters** if the arm without it (or with only it) differs from A in its pooled win rate against B by more than
  2 s.e. of the difference. F or V "carries the gain" if it beats B by the rule above and doesn't differ from A.
- Next to every verdict: games cut off in training, games drawn in the match. Parity above 1e-3 makes an arm invalid.
- `Bfloor`, the heuristic matches and the per-reason counts are for information.
- Everything here is provisional until the Mac's open checks pass.

## Results
All arms, three seeds. Figures from `code/score.py`, output in `results/score.txt` and `results/score.json`.

Win rate against B of the same seed, 2,000 deals a seed, each from both seats (pooled: mean of the seeds, s.e. from theirs):

| arm | seed 1 | seed 2 | seed 3 | pooled | s.e. | arm minus A (s.e. 0.005) | against the heuristic bot |
|---|---|---|---|---|---|---|---|
| A whole floor | 0.513 | 0.516 | 0.503 | **0.511** | 0.003 | | 0.816 |
| N without the five rules of 2026-12-22 | 0.512 | 0.515 | 0.497 | **0.508** | 0.003 | −0.003 | 0.809 |
| O without play_first, mulligan, keep | 0.493 | 0.512 | 0.497 | **0.501** | 0.003 | −0.010 | 0.802 |
| V advice only | 0.511 | 0.499 | 0.490 | **0.500** | 0.003 | −0.011 | 0.804 |
| L without the land rules | 0.489 | 0.503 | 0.492 | **0.495** | 0.003 | −0.016 | 0.808 |
| T without idle_step, unused_mana, harmful, swing_back | 0.480 | 0.507 | 0.482 | **0.490** | 0.003 | −0.021 | 0.796 |
| F facts only | 0.473 | 0.490 | 0.471 | **0.478** | 0.003 | −0.033 | 0.796 |
| B no floor | | | | (0.500) | | | 0.806 |

- `Bfloor` (B's net given the floor at play time, against itself without): 0.381 (0.32, 0.41, 0.41). A net that never saw
  the floor's inputs plays worse with them.
- Games drawn in the matches: at most 0.3% in any match. Parity: worst 1.7e-4 (limit 1e-3).
- Notes in training, per run of 120,000 games (B: 170,000): games cut off for more than 600 objects 0 to 13, far under 1 in
  100; "unforeseen" 2 to 17, none with questions or bad answers; "unnamed" 2 to 47; two panics in about 3 million games
  (fq-l3 update 21: "cast offered without a permanent to sacrifice"; fq-l1r update 43, on the fixed program: "an option
  names an object of the state"). Nothing over the thresholds agreed with the engine-switch session.
- Speed: with the floor 7.4 s an update, without 5.6 s.
- Decisions a game at the end: 106 with the floor, 110 without; entropy by kind the same within 0.02.
- How often the trained A nets go against advice (last 10 updates): keep 1%, harmful 1%, does_nothing 4%, free_attack 5%,
  land_colour 8%, swing_back, free_block and lost_attacker 9%, idle_step 13%, needless_chump and lethal_attack 14%,
  unused_mana 23%, small_target 26%, land_first 27%. All counts in `results/score.json`.

**Two hangs, and which program played what.** All runs and matches used main 743afc14 with Antikythera a238c266, except
`fq-l1r`, `fq-o2r` and their four matches, which used main 0447b68 with Antikythera 41881b4e (the fix; same `check sound`
hash 5edfaab2b8663cab).
- 04:27:54, `fq-l1`, update 16 (collect seed 1000018): one thread busy, the rest done. It stood for 3 h 20 min until I
  looked at 07:46; the lane has no time limit for a step. Cause, found on the Mac: in the floor's look-ahead one effect
  makes token copies whose number doubles without end, and the 600-object limit was only checked between questions.
- 09:00:21, `fq-o2`, update 36 (seed 2000041): the same, caught by a 15-minute watch at 09:17.
- Both runs were ended and skipped so the lane could go on, and trained again from the start as `fq-l1r` and `fq-o2r` on
  the fixed program; the L seed 1 and O seed 2 figures above are theirs. On the fixed program the round of `fq-l1` that
  hung ends in 11 s. The nets before the hangs are kept as `hang-i00015.safetensors` and `hang-i00035.safetensors`.
- A round without progress for 10 minutes means another hang. None came after the fix (two runs).

## Verdict
Provisional, as the whole record is.
- **The floor helps learning, by a little.** A beats B 0.511 to 0.489: 3.2 s.e. pooled, and ahead in every seed (in seed 3
  by 0.003, which alone is nothing). B had 170 updates for A's 120, so this is at equal machine time.
- **Facts alone hurt** (0.478, differs from A); **advice alone equals no floor** (0.500, differs from A). Neither carries
  the gain.
- **Every older group of advice matters**: without the land rules, the opening-hand rules or the tempo rules the floor is
  no better than no floor (0.495, 0.501, 0.490), and each differs from A by more than 2 s.e. (O by 2.1). Tempo costs
  the most to lose.
- **The five rules of 2026-12-22 do not matter** (N −0.003 from A, three seeds). The user cut them on the first seed;
  the other two agree. See `2026-12-23-mtg-floor-cut-new-advice`, also for how "switched off" differed slightly from cut.
- So the usable floor is the whole of it without those five: it pays for its cost in updates only with all of its
  parts, and then by about one point of win rate over 120 updates.
- **Antikythera** hung twice in about 2 million games before the fix and not in 240,000 after; two panics in 3 million.

## Next
- A time limit on a round, so a hang stops a run instead of holding it.
- The two panics go to the engine-switch session.
- The long run needs the user's yes, and the Mac's open checks. It would use the floor as it is on main now (15 names).

## Sources
