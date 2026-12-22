from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/02-scorer.md")
t = p.read_text()
add = """
## 7. What a new set costs

How much of S can be guessed for a card nobody has played? I predicted each card's weight from the card table, with that card left out (244 cards, 10 folds),
and scored decks with guesses only. Test: 62,458 games between held-out decks.

| Scorer | Gain | AUC |
|---|---|---|
| Fitted on 1.0M games | 0.0471 ±0.0023 | 0.671 |
| **Guessed, every card unseen, no games** | **0.0281 ±0.0018** | 0.633 |
| Guessed from stats only (mana value, power, toughness, type, keywords, colours) | 0.0280 ±0.0018 | 0.633 |
| Creature or not, nothing else | 0.0167 ±0.0014 | 0.602 |

| Games in the new set | 1,000 | 3,000 | 10,000 | 30,000 | 100,000 |
|---|---|---|---|---|---|
| Today's fit | 0.0166 | 0.0259 | 0.0370 | 0.0422 | 0.0460 |
| Cards shrunk to the average card | 0.0262 | 0.0319 | 0.0380 | 0.0427 | 0.0460 |
| Started from the guess | 0.0281 | 0.0328 | 0.0387 | 0.0431 | 0.0461 |

- The guess explains only 31% [21, 39] of the differences between cards, but 60% of the gain on whole decks. Rules text adds nothing to the stats.
- **30,000 games give about 90% of the scorer, 100,000 give 98%.** At 39 games a second that is 13 and 43 minutes. The guess saves games only below about 30,000.
- Caution: the left-out cards come from the same set, and "creatures are good" is part of what is guessed. Both may change with a real new set, or with full combat.
"""
assert "## 7. What a new set costs" not in t
p.write_text(t.rstrip("\n") + "\n" + add)
