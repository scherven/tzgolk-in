---
id: 2026-12-23-mtg-aky-panic-hunt
title: Games with trained nets on the fixed Antikythera program, to find panics that can be replayed
area: mtg
kind: probe
status: running
started: 2026-12-23 11:45
ended: 
machine: pc
asked_by: engine-switch session
recorded: live
related: [2026-12-23-mtg-floor-parts-test-aky]
---

## Question
The parts test met two panics in about 3 million training games, in rounds whose nets were not kept, so neither game can
be replayed. The engine-switch session asked for games with saved nets on the fixed program: do panics (or rounds that
stand still) turn up that can be replayed from a seed and two kept nets?


## Setup
- Program: `aky-play` of main 0447b68 with Antikythera 41881b4e (the build of `fq-l1r`), copied into the job's `bin/`.
- Job `fqhunt` (trainctl), script `code/hunt.py`: 300 rounds of `collect`, 1,000 games each, no training. `--net` the last
  averaged net of arms a, b, l, o, t, n of the parts test in turn over their three seeds, `--past` another arm's last or
  update-60 net, `--past-prob 0.5`, seeds 900000001 up, `MTG_FLOOR_OFF` as the arm had it. b's net plays in its own mode
  (no floor): `collect` takes the mode from the net.
- A round has 10 minutes; one that stands still is ended and noted. Game records are deleted after each round; notes, the
  command and the env are kept in the job folder (`rounds.jsonl`, `notes/`).


- **Second part, 12:05** (asked by the engine-switch session after the first found nothing): job `fqhunt2`, script
  `code/hunt_early.py`, same program. 603 rounds with early nets: first the two rounds of the panics themselves with the
  kept nets nearest to them (fq-l3 `nets/i00020` with seed 3000030; fq-l1r `nets/i00040` with seed 1000046, with past net
  i00000 and i00020); then 300 rounds with those two nets, new seeds; then 300 spread over updates 10, 20, 30, 40 of the
  a, f, n, o, t, v and l runs. Past net an earlier one of the same run, `--past-prob 0.2`, `MTG_FLOOR_OFF` as the arm had.

## Decision rule
Nothing to decide here: every panic and every round that stood still goes to the engine-switch session with seed, nets and
env. More than 1 failed game in 1,000 would stop any plan to train on this program.


## Results
300 rounds, 300,000 games, 5.3 s a round on average (longest 33 s). `results/summary.txt`.
- No panic. No round stood still. No round failed.
- Notes by kind: unnamed 15, unforeseen 16 (none with questions or bad answers), object_cap 5, decision_cap 1.


## Verdict
Nothing found. Finished nets on the fixed program do not meet either panic in 300,000 games; both panics of the parts
test came in early rounds of training (updates 21 and 43), where nets still play far from sensibly.


## Next
If the panics are to be caught, games with early nets are the place to look: a training run that keeps its nets of the
first 60 updates. That is the engine-switch session's call.


## Sources

