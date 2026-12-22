# Recovered verbatim from /private/tmp/claude-501/s/206007633408/scratchpad/se/an.py (via experiments/recovered/scratch) (uncommitted scratch); copied into this record 2026-12-21.
import json, math, bisect
from collections import Counter, defaultdict
from pathlib import Path
R = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync")
cards = json.load(open(R / "human/fdn-cards.json"))
M = json.load(open(R / "human/fdn-deck-model.json"))["model"]
W = M["weights"]
def ncol(d):
    m = 0
    for c in d:
        if not cards[c]["land"]: m |= cards[c]["colors"]
    return bin(m).count("1")
def feats(d):
    sp = [c for c in d if not cards[c]["land"]]
    return {"creatures": sum(cards[c]["creature"] for c in sp), "cheap": sum(cards[c]["mv"] <= 2 for c in sp),
            "expensive": sum(cards[c]["mv"] >= 5 for c in sp), "lands": sum(cards[c]["land"] for c in d), "colors": ncol(d),
            "nonbasic_land": sum(cards[c]["land"] and not cards[c]["basic"] for c in d), "mv": sum(cards[c]["mv"] for c in sp) / max(len(sp), 1)}
def s(d):
    f = feats(d); v = sum(W.get(c, 0) for c in d) + M["colors"][str(min(f["colors"], 5))]
    for g in M["shape"]:
        v += g["w"][bisect.bisect_left(g["upper"], f[g["feature"]])]
    return v, sum(W.get(c, 0) for c in d)
summary = {}
allpairs = []
for arm in ["17l-sims8", "17l-sims32", "17l-sims128", "bot-heuristic"]:
    d = R / "search-eval" / arm
    decks = [json.loads(l)["deck"] for l in open(d / "decks.jsonl")]
    n = len(decks)
    rec = defaultdict(lambda: [0, 0])
    for line in open(d / "results.jsonl"):
        j = json.loads(line)
        if j["a_seat"] != 0: continue
        x = j["deal"] % n; y = (x + 1 + (j["deal"] // n) % (n - 1)) % n
        s0, s1 = j["scores"]
        if s0 == s1: continue
        rec[x][0] += s0 > s1; rec[x][1] += 1
        rec[y][0] += s1 > s0; rec[y][1] += 1
        allpairs.append((arm, s(decks[x])[0] - s(decks[y])[0], int(s0 > s1)))
    F = {"arm": defaultdict(list), "base": defaultdict(list)}
    unseen = Counter()
    for i, dk in enumerate(decks):
        side = "arm" if i % 2 == 0 else "base"
        f = feats(dk); sv, sw = s(dk)
        for k, v in f.items(): F[side][k].append(v)
        F[side]["s"].append(sv); F[side]["card_w"].append(sw)
        if rec[i][1]: F[side]["win"].append(rec[i][0] / rec[i][1])
        if side == "arm":
            for c in dk:
                if not cards[c]["basic"] and c not in W: unseen[c] += 1
    summary[arm] = {side: {k: round(sum(v) / len(v), 3) for k, v in F[side].items()} for side in F}
    # cards the arm takes more than base
    ca, cb = Counter(), Counter()
    for i, dk in enumerate(decks):
        (ca if i % 2 == 0 else cb).update(c for c in dk if not cards[c]["basic"])
    diff = sorted(((ca[c] - cb[c]) / (n / 2), c, round(W.get(c, float('nan')), 3)) for c in set(ca) | set(cb))
    summary[arm]["more"] = [(c, round(x, 2), w) for x, c, w in diff[-8:][::-1]]
    summary[arm]["fewer"] = [(c, round(x, 2), w) for x, c, w in diff[:6]]
    # colours distribution
    summary[arm]["colors_hist_arm"] = dict(sorted(Counter(F["arm"]["colors"]).items()))
    summary[arm]["colors_hist_base"] = dict(sorted(Counter(F["base"]["colors"]).items()))
    # per-deck calibration: corr of s with real win rate
    xs = [s(dk)[0] for i, dk in enumerate(decks) if rec[i][1]]; ys = [rec[i][0] / rec[i][1] for i in range(n) if rec[i][1]]
    mx, my = sum(xs) / len(xs), sum(ys) / len(ys)
    cov = sum((a - mx) * (b - my) for a, b in zip(xs, ys)); vx = sum((a - mx) ** 2 for a in xs); vy = sum((b - my) ** 2 for b in ys)
    summary[arm]["corr_s_win"] = round(cov / math.sqrt(vx * vy), 3)
    summary[arm]["games_per_deck"] = round(sum(r[1] for r in rec.values()) / n, 1)
print(json.dumps(summary, indent=1))
# pooled game-level calibration: bins of s difference -> win rate vs model prediction sigma(diff)
bins = defaultdict(lambda: [0, 0])
for _, dd, w in allpairs:
    b = max(-3, min(3, round(dd / 0.25))); bins[b][0] += w; bins[b][1] += 1
print("s diff bin -> real win (n) | model sigma")
for b in sorted(bins):
    print(f"{b*0.25:+.2f}  {bins[b][0]/bins[b][1]:.3f} ({bins[b][1]})  {1/(1+math.exp(-b*0.25)):.3f}")
