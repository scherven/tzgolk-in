# recovered verbatim from wingspan/data.nosync/experiments/explore-check/analyse.py (collapse check); never committed; copied by the 2026-12-21 Wingspan backfill
"""Exploration check: at their net's decisions (xarena --shadow, side=theirs),
how sure is our net, and how much prior and search attention does it give the
move their net picked? By round, and for their bird picks by power colour.
usage: python3 analyse.py SHADOW.jsonl [...]   (run from wingspan/)"""
import json, math, re, sys, collections as C

col, flock = {}, {}
for m in re.finditer(r'name: "([^"]+)".*?color: PowerColor::(\w+), predator: \w+, flocking: (\w+)', open("src/data/cards.rs").read()):
    col[m.group(1)], flock[m.group(1)] = m.group(2), m.group(3) == "true"

def kind(r):
    s = r["theirs"]
    if s in col:
        return "tuck bird" if flock[s] else f"{col[s].lower()} bird"
    return None

for path in sys.argv[1:]:
    rows = [r for r in map(json.loads, open(path)) if r.get("side") == "theirs" and r["n_legal"] > 1]
    print(f"\n== {path}  ({len(rows)} of their decisions with a choice)")
    print(f"  {'group':28s}{'n':>6s}{'agree':>7s}{'prior on theirs':>17s}{'(uniform)':>10s}{'visits on theirs':>18s}{'norm. entropy':>15s}")
    def show(lbl, rs):
        if not rs:
            return
        n = len(rs)
        ag = sum(r["agree"] for r in rs) / n
        pr = sum(r["theirs_prior"] or 0 for r in rs) / n
        un = sum(1 / r["n_legal"] for r in rs) / n
        vi = sum(r["theirs_visits"] or 0 for r in rs) / n
        ex = [r for r in rs if r["n_legal"] <= 6 and len(r["top"]) == r["n_legal"]]
        ent = (sum(-sum(p * math.log(p) for p in (t[3] for t in r["top"]) if p > 0) / math.log(r["n_legal"]) for r in ex) / len(ex)) if ex else float("nan")
        print(f"  {lbl:28s}{n:6d}{ag:7.2f}{pr:17.3f}{un:10.3f}{vi:18.3f}{ent:15.2f}")
    for rd in range(4):
        show(f"round {rd + 1}", [r for r in rows if r["round"] == rd])
    print("  -- round 1, by decision")
    by = C.defaultdict(list)
    for r in rows:
        if r["round"] == 0:
            by[r["frame"]].append(r)
    for k, rs in sorted(by.items(), key=lambda x: -len(x[1]))[:8]:
        show(k, rs)
    print("  -- their bird picks (play or keep), by power")
    for rd in ((0,), (1, 2, 3)):
        g = C.defaultdict(list)
        for r in rows:
            if r["round"] in rd and kind(r):
                g[kind(r)].append(r)
        for k, rs in sorted(g.items()):
            show(f"{'r1' if rd == (0,) else 'r2-4'} {k}", rs)
