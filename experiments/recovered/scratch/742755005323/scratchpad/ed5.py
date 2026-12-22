from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/02-scorer.md"); t = p.read_text()
a = "the new scorer to the letter, the other seats the one before it (24 draws of the luck, 500 pods each)."
assert t.count(a) == 1
t = t.replace(a, a + "\n(The error matrix alone gives 1.7 points of luck on the final drafter's real decks at 154k games, a bit less than the 2.1 above. So the toy does not exaggerate the luck.)"); p.write_text(t)
