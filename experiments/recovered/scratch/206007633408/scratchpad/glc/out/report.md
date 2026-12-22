# Game length check: mac-play-dense

| arm | games | turns/player | p10–p90 | win on play | win on draw | winner life | loser life | attackers/turn | blockers/turn | no-block share |
|---|---|---|---|---|---|---|---|---|---|---|
| bots | 6 | 5.92 | 5.0–7.0 | 0.500 | 0.500 | 18.2 | -2.0 |  |  |  |
| net-i0 | not run | | | | | | | | | |
| net-i10 | not run | | | | | | | | | |
| net-i20 | not run | | | | | | | | | |
| net-i120 | not run | | | | | | | | | |
| latest-argmax | not run | | | | | | | | | |
| latest-vs-bot | not run | | | | | | | | | |
| 17Lands | 791159 | 9.31 | | 0.556* | 0.535* | | | | | |

Turns per player: the game's turn counter / 2 (17Lands counts the player's own turns).
*17Lands rates are the 17Lands player's own (they win about 55%), so both are above 0.5; compare the gap.

Reading it: if `bots` is near 17Lands' length, the engine and decks are not what makes our games short. If the early nets play long games and the late ones short, with more attackers and fewer blockers per turn, a higher no-block share and a lower loser life, the net learned to race.
