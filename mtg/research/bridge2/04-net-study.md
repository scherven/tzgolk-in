# 04. Is the play net too small, or are its inputs the limit?

2026-12-21. DRAFT: the rules below were written before the main runs (19:00). Results follow as they arrive.

## Rules set before the runs

| Question | What would change the decision |
|---|---|
| 1. Size of the value net | If 512 or 1024 wide, or 12 blocks, beats 256 x 6 on the test games at 18,000 training games by more than the paired 95% interval, size is worth paying for |
| 2. Size of the policy net | If a net of 1/4 the size or less gets KL ≤ 0.02 from c08 (the size of one of its training updates) and plays within the arena interval of c08, size is not what holds c08 back |
| 3. Extra targets | They go into the next run if they beat the plain value by more than the paired interval at the same number of games |
| 4. Ids or card text | If dropping the free per-card vectors costs nothing beyond the interval, one net can serve many sets |
| 5. Better inputs | If a net that sees a list of objects beats the best MLP on the value by more than the paired interval, inputs are the lever |
| 6. Fight facts or bytes (asked for at 19:42) | If a net that is told what the fight does (who dies, damage stopped) beats a net that gets the bytes of both creatures by more than the paired interval, feed the facts. If not, the bytes are enough. If six times the training or a bigger net closes the gap for the bytes, the facts only save time |
| 7. The size of the next policy step | The net that learns more, from the same games, about which move beats c08's average choice is the better one to train on, whatever its value error says |
| 8. How to make one update from logged games (asked for at 20:48) | Same start (c08), same advantages, same size of step (mean KL 0.02), judged on other games. Arms: PPO's loss or a fit of move values; 1,000, 4,000 or 18,000 games; 1 to 10 passes. The factor whose change moves the gain by more than its paired interval is the one to change in the next run. If c08 merely made less random gains as much at the same KL, the update taught nothing |

Rule 6 was fixed before its runs but written here at 20:05, when the block rows had been read and the attack rows, the longer runs and all rows of rule 7 had not. Rule 8 was written at 20:55, before its runs.
## Results so far (working notes, 20:30; to be rewritten)

Test games: 4,000 (322,475 decisions), never trained on. Intervals: 95%, resampling games, differences paired.

**Size of the value net.** Explained variance (EV) of the final result:

| Training games | 128 x 2 (2.0M) | 256 x 6 (3.3M) | 1024 x 12 (31M) |
|---|---|---|---|
| 2,000 | 0.345 | 0.341 | 0.346 |
| 5,000 | 0.374 | 0.372 | 0.374 |
| 10,000 | 0.389 | 0.390 | 0.392 |
| 18,000 | 0.400 | (running) | (queued) |

c08's own value head: 0.314 [0.300, 0.329]. A 256 x 6 net trained on 2,000 games already beats it by 0.027 [0.018, 0.036].
Ten times the weights buy +0.001 to +0.005; twice the games buy about +0.015.

**What c08 cannot see** (23,000 games, 110,725 block decisions). In 14.3% of its block decisions the chosen move has a look-alike: another move with exactly the same inputs but a different fight. Always taking the better one would be worth +0.94 points of win rate per player and game [+0.52, +1.41].

**Fight facts or bytes** (`net_study_combat.py`, 5,000 test games, 3 seeds, 18,000 training games). Gain of a small policy step on these decisions, in points of win rate per player and game:

| Inputs of a move | Blocks, by value nets | Blocks, by results | Attacks, by value nets | Attacks, by results |
|---|---|---|---|---|
| today | +0.26 [0.17, 0.35] | +0.33 [0.10, 0.56] | +0.41 [0.33, 0.51] | +0.10 [-0.15, 0.35] |
| + creature bytes | +0.68 [0.48, 0.89] | +0.74 [0.39, 1.11] | +0.45 [0.33, 0.58] | +0.06 [-0.23, 0.35] |
| + computed facts | +1.57 [1.28, 1.83] | +1.79 [1.33, 2.27] | +1.25 [1.10, 1.41] | +0.79 [0.45, 1.15] |
