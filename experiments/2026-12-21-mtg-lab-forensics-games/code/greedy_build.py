#!/usr/bin/env python3
# Copied verbatim from mtg/tools/greedy_build.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""The deck scorer's greedy builder in Python: the same deck that
mtg/ai/src/deck_model.rs (DeckModel::build) makes from a pool, for analyses
that start from pools stored in room event files or label batches.

usage: python3.12 mtg/tools/greedy_build.py --model S.json --pools FILE.jsonl --out DECKS.jsonl
       python3.12 mtg/tools/greedy_build.py --model S.json --check STATS.jsonl

--pools: one JSON object per line with "picks" or "pool" (card names); writes
         {"deck": [40 names]}, basics split by colour as scorer_gen.full does.
--check: compares with `mtg-draft stats --log ...` run with the same
         MTG_DECK_MODEL (2026-12-21, s-current: 240 of 240 decks identical).

The card table (human/fdn-cards.json, card attributes only) has no colours for
lands, so the two-colour lands of FDN are listed here; another set needs its own.
"""
import argparse
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
CARDS = json.loads((REPO / "mtg/data.nosync/human/fdn-cards.json").read_text())
BASICS = ("Plains", "Island", "Swamp", "Mountain", "Forest")
FEATURES = ("creatures", "cheap", "expensive", "lands")
# Colour bits: W 1, U 2, B 4, R 8, G 16.
LAND_COLORS = {"Bloodfell Caves": 12, "Blossoming Sands": 17, "Dismal Backwater": 6, "Jungle Hollow": 20,
               "Rugged Highlands": 24, "Scoured Barrens": 5, "Swiftwater Cliffs": 10, "Thornwood Falls": 18,
               "Tranquil Cove": 3, "Wind-Scarred Crag": 9}
OFF_SUPPORT = 0.1


def info(c):
    """(colour bits, land, creature, mana value)"""
    v = CARDS.get(c, {})
    land = bool(v.get("land"))
    return (LAND_COLORS.get(c, 0) if land else v.get("colors", 0)), land, bool(v.get("creature")) and not land, v.get("mv", 0)


class Builder:
    def __init__(self, path):
        m = json.loads(Path(path).read_text())["model"]
        self.w = dict(m["weights"])
        self.land_w = self.w.pop("#lands", 0.0)
        self.color_w = [float(m["colors"].get(str(k), 0.0)) for k in range(6)]
        self.shape = [(FEATURES.index(g["feature"]), g["upper"], g["w"]) for g in m["shape"]]
        self.lo, self.hi = ([m["support"][f][k] for f in FEATURES] for k in (0, 1))
        self.n_spells = m["support"]["spells"]

    def weight(self, c):
        return self.w.get(c, 0.0)

    def build(self, pool):
        """(s of the deck, its spells and nonbasic lands)"""
        pool = [c for c in pool if c not in BASICS]
        inf = {c: info(c) for c in set(pool)}
        spells = sorted((c for c in pool if not inf[c][1]), key=lambda c: -self.weight(c))
        lands = sorted((c for c in pool if inf[c][1] and self.weight(c) > self.land_w), key=lambda c: -self.weight(c))
        top = max(self.color_w[:3]) + sum(max(w) for _, _, w in self.shape)
        plans, short = [], []
        for allowed in (a for a in range(32) if bin(a).count("1") <= 2):
            cand = [c for c in spells if not inf[c][0] & ~allowed]
            mine = [c for c in lands if not inf[c][0] & ~allowed]
            for nl in range(self.lo[3], self.hi[3] + 1):
                n = 40 - nl
                if not self.n_spells[0] <= n <= self.n_spells[1]:
                    continue
                if len(cand) < n:
                    short.append((cand, mine, nl))
                else:
                    plans.append((sum(map(self.weight, cand[:n])) + self.land_part(mine, nl) + top, cand, mine, nl))
        best = None
        for bound, cand, mine, nl in sorted(plans, key=lambda p: -p[0]):
            if best and bound <= best[0]:
                break
            r = self.search(cand, mine, nl, inf)
            best = r if best is None or r[0] > best[0] else best
        for cand, mine, nl in short if best is None else ():
            r = self.search(cand, mine, nl, inf)
            best = r if best is None or r[0] > best[0] else best
        return best or (0.0, [])

    def land_part(self, lands, nl):
        k = min(len(lands), nl)
        return sum(map(self.weight, lands[:k])) + self.land_w * (nl - k)

    def search(self, cand, lands, nl, inf):
        """Best cards by weight, then the best single swap while s rises."""
        n = min(40 - nl, len(cand))
        missing = 40 - nl - n
        feats = [(int(inf[c][2]), int(inf[c][3] <= 2), int(inf[c][3] >= 5)) for c in cand]
        cols, w = [inf[c][0] for c in cand], [self.weight(c) for c in cand]
        chosen = [i < n for i in range(len(cand))]
        cnt = [sum(feats[i][f] for i in range(n)) for f in range(3)]
        pips = [sum(cols[i] >> k & 1 for i in range(n)) for k in range(5)]
        total, land, memo = sum(w[:n]), self.land_part(lands, nl), {}

        def value(cnt, pips, total):
            key = tuple(cnt)
            if key not in memo:
                off = missing + sum(max(self.lo[f] - cnt[f], 0) + max(cnt[f] - self.hi[f], 0) for f in range(3))
                full = (*key, nl)
                memo[key] = sum(ws[sum(u < full[f] for u in up)] for f, up, ws in self.shape) - OFF_SUPPORT * off
            return total + land + self.color_w[sum(p > 0 for p in pips)] + memo[key]

        cur = value(cnt, pips, total)
        for _ in range(64):
            best = None
            for o in (i for i in range(len(cand)) if chosen[i]):
                for i in (j for j in range(len(cand)) if not chosen[j]):
                    c2 = [cnt[f] - feats[o][f] + feats[i][f] for f in range(3)]
                    p2 = pips if cols[o] == cols[i] else [pips[k] - (cols[o] >> k & 1) + (cols[i] >> k & 1) for k in range(5)]
                    v = value(c2, p2, total - w[o] + w[i])
                    if v > cur + 1e-6 and (best is None or v > best[0]):
                        best = (v, o, i, c2, p2)
            if best is None:
                break
            cur, o, i, cnt, pips = best
            chosen[o], chosen[i] = False, True
            total += w[i] - w[o]
        return cur, [c for c, x in zip(cand, chosen) if x] + lands[:min(len(lands), nl)]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--model", required=True)
    ap.add_argument("--pools")
    ap.add_argument("--out")
    ap.add_argument("--check")
    a = ap.parse_args()
    b = Builder(a.model)
    if a.check:
        seats = [q for line in open(a.check) for q in json.loads(line)["game"]["seats"]]
        same = sum(sorted(b.build(q["picks"])[1]) == sorted(q["deck"]) for q in seats)
        print(f"{same} of {len(seats)} decks identical")
    if a.pools:
        from scorer_gen import full
        with open(a.out, "w") as f:
            for line in open(a.pools):
                r = json.loads(line)
                pool = [c["card"] if isinstance(c, dict) else c for c in r.get("pool") or r["picks"]]
                f.write(json.dumps({"deck": full(b.build(pool)[1], CARDS)}) + "\n")


if __name__ == "__main__":
    main()
