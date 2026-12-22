from pathlib import Path
p = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/scorer_bodies.py")
t = p.read_text()
old = """        print(f"\\nwhole decks, real games ({ok.sum()} decks, {q.sum()} games): win-rate points per extra card, all counts together and one at a time")
"""
new = """        print(f"\\nwhole decks, real games ({ok.sum()} decks, {q.sum()} games): win-rate points per extra card of each kind, one kind at a time")
"""
assert t.count(old) == 1
t = t.replace(old, new)
old2 = """    if a.out:
        Path(a.out).write_text"""
new2 = """        # Together: a deck has about 23 spells, so each number is against a noncreature spell in the same slot.
        kinds = {"creature, mana value 1-2": cre & (mv <= 2), "creature, mana value 3": cre & (mv == 3), "creature, mana value 4": cre & (mv == 4), "creature, mana value 5+": cre & (mv >= 5),
                 "extra if toughness 4+": body & (H >= 4), "extra if flying": cre & kw[:, 0]}
        Z = np.stack([M[:, full(m)].sum(1)[ok] for m in kinds.values()] + [M[:, T["land"]].sum(1)[ok], np.ones(ok.sum())], 1).astype(float)
        c, *_ = np.linalg.lstsq(Z, win[ok], rcond=None)
        e = win[ok] - Z @ c
        se = np.sqrt(np.diag(np.linalg.inv(Z.T @ Z)) * e.var())
        out["decks_joint"] = {}
        print("  together, against a noncreature spell in the same slot (land count held fixed):")
        for j, tag in enumerate(kinds):
            out["decks_joint"][tag] = [float(100 * c[j]), float(196 * se[j])]
            print(f"    {tag:30s} {100*c[j]:+.2f} +-{196*se[j]:.2f}")
    if a.out:
        Path(a.out).write_text"""
assert t.count(old2) == 1
t = t.replace(old2, new2)
t = t.replace("""3. With --games / --decks (a scorer_free.py --table): how the real win rate of
   whole decks goes with the number of creatures, cheap creatures and
   high-toughness creatures.
""", """3. With --games / --decks (a scorer_free.py --table): how the real win rate of
   whole decks goes with the number of creatures, cheap creatures and
   high-toughness creatures, one kind at a time and all together. This is an
   association: decks with more creatures may also hold better cards.
""")
p.write_text(t)
