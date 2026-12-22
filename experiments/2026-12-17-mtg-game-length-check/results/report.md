# Game length check: mac-play-dense

| arm | games | turns/player | p10–p90 | win on play | win on draw | winner life | loser life | attackers/turn | blockers/turn | no-block share |
|---|---|---|---|---|---|---|---|---|---|---|
| bots | 398 | 9.82 | 6.5–14.0 | 0.477 | 0.523 | 15.2 | -4.6 | 0.77 | 0.14 | 0.39 |
| net-i0 | 398 | 14.78 | 9.5–21.0 | 0.505 | 0.495 | 16.2 | -2.6 | 0.57 | 0.17 | 0.35 |
| net-i10 | 400 | 10.36 | 7.0–14.5 | 0.550 | 0.450 | 16.4 | -4.1 | 0.81 | 0.21 | 0.19 |
| net-i20 | 400 | 9.32 | 6.5–12.5 | 0.552 | 0.448 | 16.2 | -4.2 | 0.87 | 0.20 | 0.20 |
| net-i120 | 400 | 8.77 | 6.0–12.0 | 0.542 | 0.458 | 16.1 | -4.1 | 0.91 | 0.18 | 0.30 |
| latest-argmax | 400 | 8.50 | 6.0–11.5 | 0.500 | 0.500 | 16.3 | -4.0 | 0.94 | 0.19 | 0.26 |
| latest-vs-bot | 399 | 8.98 | 6.5–12.0 | 0.424 | 0.576 | 15.7 | -4.6 | 0.87 | 0.16 | 0.33 |
| 17Lands | 791159 | 9.31 | | 0.556* | 0.535* | | | | | |

Turns per player: the game's turn counter / 2 (17Lands counts the player's own turns).
*17Lands rates are the 17Lands player's own (they win about 55%), so both are above 0.5; compare the gap.

Reading it: if `bots` is near 17Lands' length, the engine and decks are not what makes our games short. If the early nets play long games and the late ones short, with more attackers and fewer blockers per turn, a higher no-block share and a lower loser life, the net learned to race.
