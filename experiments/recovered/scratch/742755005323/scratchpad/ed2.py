from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/02-scorer.md")
t = p.read_text()
i = t.index("## 0. Rules set before the last three steps"); j = t.index("## 1. The ceiling")
new = """## 0. Rules set before the last steps (written 19:48; rewritten 20:25 when a third arm was added; no game of either version had been played)

One run of 25,000 distinct games now answers the first three questions. Final play net, best move, 3,456 decks in three equal arms:
**A** the final drafter's 1,152 decks as built, **B** the same decks with the weakest spell swapped for one more basic land,
**C** 1,152 decks by the cycle-0 drafter.

| Question | Rule |
|---|---|
| A vs C (about 5,500 games, ±1.3 points): did the drafter improve after its first step? The last refit predicts 0.493 for A, pooled 0.472, free 0.461, s0 0.449 | At 0.48 or less with the interval below 0.49: it went backwards, and the thin refits steered it wrong. At 0.49 or more: the free labels misjudge the new decks, and labels from the newest decks are a must |
| B vs A (about 5,500 games, ±1.3 points): does one more land help? Free predicts +2.4 points (five land bins +2.9), pooled +1.0, s0 +0.6, the last refit −1.0 | At +1.5 or more with the interval above 0: the last refit's land weights are wrong, and the 16-17 land limit taken from human decks costs the drafter real strength. At 0 or less: the free labels overrate lands on drafted decks, and their land terms need labels from new decks |
| Inside A (and A with B): how much do decks from the same packs differ in truth, and how much of it does S see? | If S's correlation with true strength inside the same packs is below 0.8, the scorer limits the draft. If the true spread inside the same packs is below 3 points, better rewards are not worth much |
| Every cycle's drafter against the one before it: which scorer predicted the real gates, above all the two rejected drafters (0.477 and 0.459)? | The scorer that ranks those two below the accepted one is the one to use |

"""
p.write_text(t[:i] + new + t[j:])
