from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/04-net-study.md')
s = p.read_text()
marker = "\n## Results so far (working notes"
s = s.split(marker)[0].rstrip("\n")
s += marker + """, 20:30; to be rewritten)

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
"""
p.write_text(s)
