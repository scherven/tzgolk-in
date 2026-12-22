from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/02-scorer.md")
t = p.read_text()
def sub(a, b):
    global t
    assert t.count(a) == 1, (t.count(a), a[:60]); t = t.replace(a, b)
sub("""a pack was luck in the fit, half of it new every cycle, and the drafter was paid to find it.
""", """a pack was luck in the fit, half of it new every cycle, and the drafter was paid to find it.

**What that costs, in a toy draft.** 8 seats, two-colour decks, the fitted card weights as truth, luck drawn from the scorer's own error matrix. Seat 0 follows
the new scorer to the letter, the other seats the one before it (24 draws of the luck, 500 pods each).

| Games behind each refit | Gain the scorer promises over the last drafter | Real gain | Real loss against a scorer without luck |
|---|---|---|---|
| 50k | +4.1 ±0.6 | −2.8 ±1.0 | 8.3 ±1.0 |
| **154k, as in the run** | **+1.2 ±0.2** | **−0.9 ±0.5** | **2.7 ±0.5** |
| 300k | +0.6 ±0.1 | −0.2 ±0.2 | 1.1 ±0.2 |
| 500k | +0.4 ±0.1 | −0.1 ±0.1 | 0.7 ±0.1 |
| 1M | +0.2 ±0.1 | −0.1 ±0.1 | 0.3 ±0.1 |

- This is the run's pattern: a promise after every refit, and no gain or a small loss in real games.
- So the average log-loss gain is the wrong yardstick for "enough games". It is flat from 100,000 games on, but a drafter that maximises S needs about 500,000.
- Real drafters follow S less strictly, so the real cost is probably smaller than the table says. Shrinking the weights did not lower it (toy: 1 to 2 points worse).
""")
p.write_text(t)
