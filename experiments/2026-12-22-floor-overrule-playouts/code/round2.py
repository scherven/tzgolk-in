"""Paired reading of floor-round2: round2.py GAMES_DIR. Points of net+floor against the plain net."""
import json, statistics as st, sys
from pathlib import Path
R, D = {}, Path(sys.argv[1])
for arm in ("old", "new", "new-off-cancel", "soft", "final", "last"):
    R[arm] = {}
    for f in D.glob(f"{arm}.?.jsonl"):
        for l in open(f):
            try:
                e = json.loads(l)
            except ValueError:
                continue
            g = e["matches"][0]["games"][0]
            R[arm][f.stem[-1], e["seed"]] = 50.0 if g["winner"] is None else 100.0 * (g["winner"] == 0)
    v = list(R[arm].values())
    if len(v) > 1:
        print(f"{arm:15s} n={len(v)} {st.mean(v):.2f} ± {st.stdev(v)/len(v)**.5:.2f}")
for a, b in (("new", "old"), ("new-off-cancel", "new"), ("new-off-cancel", "old"), ("soft", "new-off-cancel"), ("soft", "old"), ("final", "soft"), ("final", "new-off-cancel"), ("final", "old"), ("last", "final"), ("last", "old")):
    d = [R[a][k] - R[b][k] for k in R[a] if k in R[b]]
    if len(d) > 1:
        print(f"{a} minus {b}: {st.mean(d):+.2f} ± {st.stdev(d)/len(d)**.5:.2f} (paired, {len(d)} games, {sum(x != 0 for x in d)} differ)")
