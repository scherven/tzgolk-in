# recovered verbatim from wingspan/data.nosync/experiments/c3a-probe/analyse.py (probe analysis); never committed; copied by the 2026-12-21 Wingspan backfill
"""Summarise an xarena --probe log: per decision kind, does a 10x deeper search
move toward their choice, and does their choice finish better for us (paired
counterfactual playouts by our own agent in both seats)?
usage: analyse.py X.probe.jsonl"""
import json, sys, math, collections as C

rows = [json.loads(l) for l in open(sys.argv[1])]
ACT = {"Action(0)": "bird", "Action(1)": "food", "Action(2)": "eggs", "Action(3)": "cards"}


def kind(r):
    f = r["frame"]
    if f == "ChooseAction":
        return f"Action {ACT.get(r['ours'], 'bird')}->{ACT.get(r['theirs'], 'bird')}"
    return f


def mci(xs):
    n = len(xs)
    if n == 0:
        return float("nan"), float("nan")
    m = sum(xs) / n
    if n < 2:
        return m, float("inf")
    v = sum((x - m) ** 2 for x in xs) / (n - 1)
    return m, 1.96 * math.sqrt(v / n)


def table(groups):
    print(f"{'decision (ours->theirs)':34s}{'n':>4s}{'deep=theirs':>12s}{'deep=ours':>10s}{'their visits':>16s}{'gain if theirs':>18s}")
    for k, rs in sorted(groups.items(), key=lambda x: -len(x[1])):
        n = len(rs)
        dt = sum(r["deep_best"] == r["theirs"] for r in rs) / n
        do = sum(r["deep_best"] == r["ours"] for r in rs) / n
        sv = sum((r["shallow"]["theirs"] or [0])[0] for r in rs) / n
        dv = sum((r["deep_theirs"] or [0])[0] for r in rs) / n
        # per position: mean paired difference over the n playouts
        diffs = [sum(a - b for a, b in zip(r["cf_theirs"], r["cf_ours"])) / len(r["cf_ours"]) for r in rs]
        m, ci = mci(diffs)
        print(f"{k[:34]:34s}{n:4d}{dt:12.2f}{do:10.2f}{sv:8.2f}->{dv:5.2f}  {m:+8.2f} ± {ci:5.2f}")


g = C.defaultdict(list)
for r in rows:
    g[kind(r)].append(r)
print(f"{len(rows)} probes\n")
table(g)
print()
table({"ALL": rows})
