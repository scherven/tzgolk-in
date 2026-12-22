"""Step E again, counted by workload instead of by repeat: repeats of one workload are nearly equal, so they don't make the interval narrower.
usage: by_work.py CHECK_DIR   -> per unit and kind: mean of the workloads' new/old, 95% interval over workloads, and each workload"""
import collections, json, math, statistics as st, sys
R = [json.loads(l) for l in open(sys.argv[1] + "/E.jsonl")]; T = [0, 12.71, 4.30, 3.18, 2.78, 2.57, 2.45, 2.36, 2.31]
for u in ("cyc", "ins", "cpu"):
    s = {a: st.median(r[u] for r in R if r["work"] == "start-up" and r["arm"] == a) for a in ("old", "new")}
    v = collections.defaultdict(lambda: collections.defaultdict(list))
    for r in R:
        if r["work"] != "start-up": v[r["work"]][r["arm"].split()[0]].append(r[u] - s[r["arm"].split()[0]])
    q = {w: st.fmean(a["new"]) / st.fmean(a["old"]) for w, a in v.items()}
    for k in ("replay", "self-play, mode 1", "self-play, mode 0", ""):
        x = [y for w, y in q.items() if w.startswith(k)]; n = len(x)
        print(u, f"{k or 'all':18}", f"{st.fmean(x):.3f}", f"+- {T[n-1] * st.stdev(x) / math.sqrt(n):.3f}" if n > 1 else "", f"n {n}", {w.split(': ')[1]: round(q[w], 3) for w in q if w.startswith(k)} if k else "")
