# Win rate of side a per arena results file (a draw counts half), 95% interval over deals played from both seats; with
# several files also the paired difference to the file before on shared deals. A half-written last line is left out.
import json, sys, math, statistics, collections
def load(f):
    d = collections.defaultdict(dict)
    for l in open(f):
        try: r = json.loads(l)
        except ValueError: continue
        d[r["deal"]][r["a_seat"]] = (r["scores"][r["a_seat"]] + 1) / 2
    return {k: statistics.fmean(v.values()) for k, v in d.items() if len(v) == 2}
ci = lambda x: 1.96 * statistics.stdev(x) / math.sqrt(len(x)) if len(x) > 1 else float("nan")
files = sys.argv[1:]; D = {f: load(f) for f in files}
for f in files:
    x = list(D[f].values()); print(f"{f.split('/')[-1]:36s} {len(x):5d} deals from both seats: win {statistics.fmean(x):.3f} +- {ci(x):.3f}" if x else f"{f}: no full deals yet")
for a, b in zip(files, files[1:]):
    s = sorted(set(D[a]) & set(D[b])); x = [D[b][k] - D[a][k] for k in s]
    if len(x) > 1: print(f"  {b.split('/')[-1]} minus {a.split('/')[-1]}, {len(x)} shared deals: {statistics.fmean(x):+.3f} +- {ci(x):.3f}")
