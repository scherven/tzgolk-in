---
id: 2026-12-22-card-test-speed
title: Making the card sweep's full test run faster on the Mac
area: mtg
kind: probe
status: abandoned
started: 2026-12-22
ended: 2026-12-22
machine: mac
asked_by: user
recorded: live
related: [2026-12-22-phase-set-sweep, 2026-12-22-infra-compile-time]
---

## Question

How much faster can the tester (`mtg/tools/card_tester.py`) run the full workspace tests on the Mac alone? The PC is kept for training.


## Setup

- **Starting point,** `306-cardfix-15` (commit 0632024189, 4 threads): 34 minutes, of which 26 run tests (1,568 s) and about 8 compile. One program, `integration`, takes 894 s; the other four engine shards take 66 to 96 s each.
- **Why it is slow:** its tests were timed one by one (`--report-time`). The time is spread over dozens of loop-detection tests (`mandatory_loop_draws`, `fantastic_four_bounded_loop`) of 3 to 30 s each, run without optimization.
- **Compared,** at phase commit 56d4353277, in one queue step (`code/speed.sh`), after a small edit to both the parser and the engine library each time:
  1. plain build, 4 against 8 compile jobs, tests on 8 threads;
  2. libraries built at opt-level 1 (`code/rustc-opt.sh`, a compiler wrapper), test programs left plain. Debug assertions and overflow checks stay on, because rustc drops them once a crate is optimized;
  3. the same with 4 front-end threads for the engine crate (build time only).


## Decision rule

Written before the result. The tester takes the optimized libraries if rebuild plus run is at least 20% shorter than plain with 8 threads, and the same tests pass and fail. It takes front-end threads if they shorten the rebuild by at least 10%. Swap must stay below 10 GB.


## Results

The comparison was never run: the user asked instead not to run the slow loop tests for every card (2026-12-22: "do we really need to run all of these loop tests every time we fix a card. We should run them as a sanity check once every dozen or more cards maybe").

What was measured: 2,919 of the 4,824 tests of `integration`, one by one, 6 threads, beside another batch, so the seconds are too high and only the shares count. Of 1,938 s in all, `mandatory_loop_draws` took 988 s, `fantastic_four_bounded_loop` 239 s, `loop_shortcut*` more than 380 s, `loop_period*` more than 58 s and `committed_dump_walk` 32 s: nearly 90% together. The measurement was stopped before the last tests.

## Verdict

The five groups leave the tester's full run and run by themselves once 12 cards have been accepted (`mtg/tools/card_tester.py`, stage `loops`). A failure there is traced to one hand-over by halving. Tests use 8 threads instead of 4 when the night queue is empty, and compiles 6 jobs instead of 4. Tried on the toy project (`code/toyloops.sh`): the one of five fixes that broke a loop test was named, and the check passed after its repair. The new time of a real full run is not measured yet.

## Next

Read the time of the first real full run from the tester's log. If it is still too long, `code/speed.sh` is ready to run.

## Sources

