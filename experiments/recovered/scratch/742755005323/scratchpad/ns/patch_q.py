from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study_combat.py')
s = p.read_text()
a = 'np.savez(DIR / "q" / f"{nm}.npz", **{k: v.astype(np.float32) for k, v in sc.items()})'
assert s.count(a) == 1
s = s.replace(a, 'np.savez(DIR / "q" / f"{nm}.npz", q=q.astype(np.float32), **{k: v.astype(np.float32) for k, v in sc.items()})')
p.write_text(s)
