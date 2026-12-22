---
id: 2026-12-22-card-test-speed
title: Making the card sweep's full test run faster on the Mac
area: mtg
kind: probe
status: running
started: 2026-12-22
ended: 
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


## Verdict


## Next


## Sources

