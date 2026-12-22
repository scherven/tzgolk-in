# recovered verbatim from wingspan/data.nosync/experiments/c4a-diag/analyse.py (diag analysis); never committed; copied by the 2026-12-21 Wingspan backfill
"""c4a diagnostics (reports/Self play setups for board games.md checklist).
usage: python3 analyse.py   (in data/experiments/c4a-diag)
1. sweep: margin vs their net by sims (*.summary.json)
2. diag.jsonl: noise floor, value accuracy vs ceiling, Q gap vs Q noise,
   search target vs prior sharpness. Q is sigmoid(margin/25): near 0.5,
   0.01 of Q is about 1 point of margin."""
import json, math, os, statistics as S, collections as C

print("== 1. strength vs search size (our margin vs their net)")
for n, lbl in [("p0", "raw policy, no search"), ("s8", "8 sims"), ("s32", "32 sims"), ("s200", "200 sims"), ("s800", "800 sims")]:
    f = f"{n}.summary.json"
    if os.path.exists(f):
        s = json.load(open(f))
        m, ci = s["our_margin"]
        print(f"  {lbl:24s} games {s['games']:4d}  margin {m:+6.1f} ± {ci:4.1f}  win {s['our_win_share'][0]:.2f}")

rows = []
for l in open("diag.jsonl"):
    try:
        r = json.loads(l)
    except json.JSONDecodeError:
        continue
    if "finish" in r:
        rows.append(r)
print(f"\n== 2. {len(rows)} positions from {len({r['game'] for r in rows})} games")
by = C.defaultdict(list)
for r in rows:
    by[r["round"]].append(r)

def var(xs):
    return S.pvariance(xs) if len(xs) > 1 else float("nan")

print("\n-- noise floor: spread of one game's result from the same position (k reseeded finishes)")
print(f"  {'round':6s}{'n':>5s}{'sd within':>11s}{'sd real':>9s}{'explainable':>13s}{'games for ±1pt':>16s}")
for rd in sorted(by):
    rs = by[rd]
    k = len(rs[0]["finish"])
    within = S.mean(var(r["finish"]) * k / (k - 1) for r in rs)  # unbiased
    real = var([r["real"] for r in rs])
    means = var([S.mean(r["finish"]) for r in rs])
    expl = max(0.0, means - within / k) / real if real > 0 else float("nan")
    print(f"  {rd + 1:<6d}{len(rs):5d}{math.sqrt(within):11.1f}{math.sqrt(real):9.1f}{expl:13.2f}{(2 * math.sqrt(within)) ** 2:16.0f}")
print("  (explainable = share of the real result's variance that the position decides;"
      " games for ±1pt = outcomes needed to pin one position's value to ±1 point, 95%)")

print("\n-- value head: predicted margin vs real, against the ceiling the noise allows")
print(f"  {'round':6s}{'R2 net':>8s}{'ceiling':>9s}{'bias':>7s}{'R2 net vs finish mean':>23s}")
for rd in sorted(by):
    rs = [r for r in by[rd] if r.get("net")]
    if len(rs) < 5:
        continue
    real = [r["real"] for r in rs]
    pred = [r["net"]["margin"] for r in rs]
    fm = [S.mean(r["finish"]) for r in rs]
    def r2(y, x):
        try:
            return S.correlation(x, y) ** 2
        except Exception:
            return float("nan")
    k = len(rs[0]["finish"])
    within = S.mean(var(r["finish"]) * k / (k - 1) for r in rs)
    ceil = max(0.0, var(fm) - within / k) / var(real)
    print(f"  {rd + 1:<6d}{r2(real, pred):8.2f}{ceil:9.2f}{S.mean(a - b for a, b in zip(real, pred)):+7.1f}{r2(fm, pred):23.2f}")

print("\n-- search: is the gap between the top two moves bigger than the search's own noise?")
print(f"  {'round':6s}{'n':>5s}{'top-2 gap':>11s}{'gap noise':>11s}{'gap/noise':>11s}{'same best':>11s}")
for rd in sorted(by):
    gaps, sds, agree = [], [], []
    for r in by[rd]:
        sr = r["searches"]
        if len(sr) < 2:
            continue
        tot = [sum(s["n"][i] for s in sr) for i in range(r["n_legal"])]
        order = sorted(range(r["n_legal"]), key=lambda i: -tot[i])
        a, b = order[0], order[1]
        d = [s["q"][a] - s["q"][b] for s in sr if s["q"][a] is not None and s["q"][b] is not None]
        if len(d) < 2:
            continue
        gaps.append(abs(S.mean(d)))
        sds.append(S.stdev(d))
        best = [max(range(r["n_legal"]), key=lambda i: s["n"][i]) for s in sr]
        agree.append(sum(best[i] == best[j] for i in range(len(best)) for j in range(i + 1, len(best))) / (len(best) * (len(best) - 1) / 2))
    if gaps:
        print(f"  {rd + 1:<6d}{len(gaps):5d}{S.mean(gaps) * 100:9.2f}pt{S.mean(sds) * 100:9.2f}pt{S.median(g / max(s, 1e-6) for g, s in zip(gaps, sds)):11.2f}{S.mean(agree):11.2f}")
print("  (pt = Q x 100, about one point of margin; gap noise = sd of the gap across independent searches)")

print("\n-- sharpness: normalised entropy of the prior and of the search's visit target")
print(f"  {'round':6s}{'prior':>8s}{'target':>8s}{'KL(target|prior)':>18s}{'prior max':>11s}{'target max':>12s}")
def H(p):
    return -sum(x * math.log(x) for x in p if x > 0)
for rd in sorted(by):
    pe, te, kl, pm, tm = [], [], [], [], []
    for r in by[rd]:
        n = r["n_legal"]
        if not r["priors"] or n < 2:
            continue
        p = r["priors"]
        for s in r["searches"]:
            t = s["n"]
            z = sum(t)
            if z == 0:
                continue
            t = [x / z for x in t]
            pe.append(H(p) / math.log(n)); te.append(H(t) / math.log(n))
            kl.append(sum(a * math.log(a / max(b, 1e-9)) for a, b in zip(t, p) if a > 0))
            pm.append(max(p)); tm.append(max(t))
    if pe:
        print(f"  {rd + 1:<6d}{S.mean(pe):8.2f}{S.mean(te):8.2f}{S.mean(kl):18.3f}{S.mean(pm):11.2f}{S.mean(tm):12.2f}")
