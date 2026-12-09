# Is 4p-b stuck in a local maximum? (2026-12-09)

These are measurements of 4p-b around iteration 700, with four copies of the net in each game. Sources:
- 24 games where every seat played the net's top choice;
- play-outs at sampled positions (200 or 150 per move, paired, with the net playing every seat);
- 1,000 games per lineup, sampled moves, for the forced-opening tests.

Play-outs use the net's own play after the tested move. They therefore undervalue any line the net would not follow up properly, such as Pottery II then III, or cotton. Read them as "good for this net", not "good".

## Findings

| Concern | What we measured | Verdict |
|---|---|---|
| Double rail links | 2.06 per player-game, 85 of them in rail round 1. Taken every time one was affordable (0 declined). | Not a gap. The limit is cash, coal and a brewery's beer. |
| Pottery III | Pottery I 0.7 per player-game. Pottery II built 3 times in 24 games. Pottery III never built and never even legal. Pottery II moves tested 0 to −11 VP against the net's choice. | Real gap, but the test can't settle it: the net never follows up with Pottery III. The usual route develops Pottery II away; the net does that only 0.04 times per player-game (Brewery I and Coal I: about 1 each). |
| Scout then double develop | Round 1: 57% scout. Round 2: 37% develop (Brewery I, Coal I, Manufacturer I). Scouting early costs no action later (the canal deck has spare cards). The round-1 scout tested best or tied on 6 deals. A forced "fast opener" (no Scout or Develop in canal rounds 1–2) loses 4.5 VP against 3 normal seats; 1 normal seat gains +6.2 VP against 3 fast openers. | Strong for this net, but the fast openers are untrained at that line. It is unknown whether a trained fast opener punishes it. |
| Loans | 3.5 per player-game. About 1 per player in the last canal round (cash for rail round 1). Early-canal loans come with £1–8 left after the opening. Non-loan alternatives tested 0 to −22 VP, with one exception (+4.5). | Consistent with its style. The loans follow from the opening and the rail round-1 rush. |
| Sales | 2.4 sells per player-game, yet 96% of sellable tiles are sold (flipped) by the end. It builds few of them: 3.2 coal, 2.7 brewery, 1.6 iron flipped by consumption vs 1.9 Manufacturer and 0.7 Pottery. | Not a selling problem; it's what the net builds. In a field of four link-heavy copies, coal and beer get used up and flip for free. |

## Why a local maximum is plausible

1. **Monoculture.** Every opponent is a copy, or a recent past copy, of the same style. A strategy's value depends on the field: a slow opener is safe when nobody punishes it, and coal and beer flip fast when everyone builds links.
2. **Long chains get no credit.** Pottery I → II → III → IV → V, the Manufacturer levels beyond II, and cotton all pay off only several actions later. At its current entropy, sampling at temperature 1 almost never completes such a chain, so PPO never sees the payoff. The first 4p-cotton attempt showed the other side: a forced move that loses is pushed toward 0 forever.
3. **Self-evaluation is circular.** Both play-outs and PPO advantages use the same net's follow-up play.

## Ways around it, cheapest first

A. **Forced-plan curricula (the 4p-cotton mechanism).**
   - Plan 3, "pottery" (built): the develop route. From canal round 2 on, take the next step whenever it's legal: build Pottery I, develop Pottery II away (including as the second half of a double develop), build Pottery III. Building Pottery II is never forced. Untrained, the planned seat completes the route in almost every game (2.9 forced steps per game) and finishes 31 VP behind, about where cotton started (−30).
   - A "high manufacturer" plan along the same lines.
   - The planned seat is trained on, with the 0.1% floor, so the net learns the follow-ups. Its margin over iterations tells us whether the chain can compete.
   - 4p-cotton is the pilot: its forced seat went from −30 to −23 VP by iteration 120. Watch whether the free cotton rate rises.

B. **Style opponents (diversity).**
   - Run plan 2, "fast opener", on 1–3 random seats in about half of training games.
   - The shared net learns to play fast openings well and to face them. If a trained fast opener catches up (its margin reaches ≥ 0), the scout-develop opening is not dominant and the net adapts. This tests the "punish the slow opener" idea, and loans should follow.

C. **Exploiter runs.**
   - One learning seat against 3 frozen 4p-b seats. This needs `collect --past` to cover 3 seats.
   - Any margin it finds is exploitability; add the exploiter to the opponent pool. More work than A and B.

D. **Measuring progress.**
   - A per-checkpoint "habits report" (these probes as a tool): round-1 scout rate, round-2 develop rate, loans, Pottery II+ builds, sellable tiles, cotton.
   - A cross-play table between branches, with mixed seats.
   - The BrassZero benchmark (about 60 VP) is too weak to tell these apart.

Not recommended: raising entropy across the board (untargeted; it dulls the whole policy), and search-guided targets (failed earlier).
