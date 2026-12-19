#!/usr/bin/env python3
"""Put any card scores ({card: value}) on the heuristic drafter's own value
scale, so `heuristic:values=FILE` drafts and builds with them: each card gets
the heuristic `card_value` at the same rank (quantile mapping), so only the
ORDER of the scores matters, never their units.

usage: python3.12 mtg/tools/values_file.py SCORES.json REF.json OUT.json
REF.json: {card: heuristic card_value} for the set (e.g. from a room file's
build pool_weights; see mtg/HEURISTIC_PLAN.md).
"""
import json, sys
import numpy as np

scores, ref, out = (json.load(open(sys.argv[1])), json.load(open(sys.argv[2])), sys.argv[3])
q = np.sort(np.array(list(ref.values()), float))
names = [n for n, v in scores.items() if v is not None]
order = np.argsort(np.argsort([scores[n] for n in names], kind="mergesort"), kind="mergesort")
pos = order / max(1, len(names) - 1)
vals = np.interp(pos, np.linspace(0, 1, len(q)), q)
json.dump({n: round(float(v), 4) for n, v in zip(names, vals)}, open(out, "w"))
print(f"{len(names)} cards -> {out}")
