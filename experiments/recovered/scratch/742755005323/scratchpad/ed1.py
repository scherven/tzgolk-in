from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/research/bridge2/02-scorer.md")
t = p.read_text()
i = t.index("- **On trained decks the extras do not hold up.**"); j = t.index("- So keep the linear form.")
t = t[:i] + """- **On new decks the extras add nothing.** I scored 36,000 pod games of the final play net with the same corrections. On the final drafter's decks (11,255 games) the bins gave −0.0001 ±0.0003, the pairs +0.0001 ±0.0002, DeepSets −0.0001 ±0.0004. On the cycle-0 drafter's decks (19,768 label games) bins and DeepSets had gained 0.0006 and 0.0005 (±0.0003), so that did not repeat.
""" + t[j:]
p.write_text(t)
