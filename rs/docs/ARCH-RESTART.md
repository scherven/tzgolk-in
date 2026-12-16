# The Architecture restart test

**Shelved 2026-12-15, before it started:** cancelled at the user's request to free the Mac, to run when there's time. Nothing had run; the start positions in `data.nosync/arch/` are kept. To run it:

    python3.12 selfplay/tools/service.py remove tzolkin-arch
    python3.12 selfplay/tools/service.py start tzolkin-arch --log rs/data.nosync/arch/test.log -- \
        /usr/local/bin/python3.12 rs/tools/arch_test.py --wait SERVICE-TO-WAIT-FOR

Is early Architecture weak, or did the AI never learn it? The Tzolk'in twin of
the Brass "Pottery restart test" (`selfplay/LEAGUE.md`). Set up 2026-12-14;
rule written before any run.

## What stored games already say

64,000 self-play games of gen0025 and genm0001-3 (`bin/trackstats`):

- 7.0% of seats max Architecture, but late: day 22 on average. 0.9% hold level
  3 by day 17, and 0.14% by day 13.
- The few that get there early do well. Margin over the other three seats, by
  the day level 3 is first seen: days 0-5 +9.1 ±1.8 (n 117), 6-9 +3.7 ±1.6
  (136), 10-13 +3.4 ±1.8 (97), 14-17 +1.5 ±0.4 (1,911), 18-21 -0.8 ±0.3, later
  -1.9 ±0.2. This is an association: those seats may have had good deals.
- The search did not expect it. At that moment, in units of tanh(points vs the
  table mean / 25) (`trackstats --split`, each set scored by the net that played it):

  | level 3 first seen | net alone | hand-written evaluator | search | actual |
  |---|---|---|---|---|
  | days 0-5 | +0.038 | -0.203 | -0.096 | +0.251 |
  | days 6-9 | +0.028 | -0.296 | -0.140 | +0.103 |
  | days 14-17 | -0.007 | -0.249 | -0.099 | +0.043 |
  | days 22-27 | -0.042 | -0.097 | -0.054 | -0.054 |

  The agent's leaf value is half net, half `eval::heuristic` (`@0.5`), and most
  of the error is in the hand-written half. Training cannot remove that half's
  error, and it steers every self-play game the net learns from.

So there are two suspects: the evaluator's price, and the net's lack of
practice. The test separates them.

## The repair

`phase::ARCH_REPAIR` adds, by level and day, the evaluator's average error for
seats on the track relative to seats at level 0. `bin/archfit` fitted it on
gen0025, genm0001 and genm0002. On genm0003, which it had not seen, the error is
the same (level 3, days 14-17: +0.299 fitted, +0.306 there). It is off unless an
agent spec says `@0.5+arch`. It inherits the caveat above: if early Architecture
seats did well for other reasons, the repair overpays, and the races will show a
loss.

## The runs (`tools/arch_test.py`)

0. genm0004 with the repair against genm0004 without. No training.
1. Three arms, each 4,000 self-play games by genm0004 at 2,048 simulations, then
   2,000 training steps from genm0004: `control` (normal), `starts` (40% of
   games begin at a stored position where a seat has just reached Architecture
   1, 2 or 3, each equally likely), `both` (starts and the repair).
2. Each net plays one seat against three control seats, at 512 simulations: 200
   deals x 4 seats from the setup, and 300 held-out positions per level (from
   genm0003; the training positions come from the other three sets).

One seed per arm, so a small difference between arms can be luck of training;
the two arms with starts are a partial check on each other.

Start positions (in `data.nosync/arch/`, not in git):

    target/release/archstarts data/arch/train 4000 data/replay-gen0025 data/replay-genm0001 data/replay-genm0002
    target/release/archstarts data/arch/held 400 data/replay-genm0003

## The rule

1. **Learned to use it**: from held-out positions with level 3 just reached, the
   seat scores at least 1 point more than control does in the same positions,
   clear of 0 (95%).
2. **Chooses it early**: in normal games, its seat holds level 3 by day 17 in at
   least 3% of games and at least twice as often as its control opponents.
3. **Strength**: its centred score against three controls is clear of 0 (95%);
   resolution is about ±0.7 points.

| 2 early | 3 strength | reading |
|---|---|---|
| yes | gain | It was missed. Repeat with a second seed, then adopt. |
| yes | no difference | A fair alternative: the game offers it, nothing was lost by skipping it. |
| yes | loss | Early Architecture really is weak; the good early seats had good deals. |
| no | any | Practice did not make it worth its blocks. If 1 is yes, using it was never the obstacle, the price is. |

If `repaired` (no training) already gains, the hand-written evaluator was the
cause, not the net. If only `both` moves, it took both.
