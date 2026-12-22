#!/usr/bin/env python3
# Copied verbatim from mtg/tools/scorer_bodies.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""What a deck scorer pays for: its card weights against creature count, cheap
bodies, power and toughness. A before / after picture for changes to combat.

usage: python3.12 mtg/tools/scorer_bodies.py SCORER.json [--games GAMES.npz --decks DECKS.jsonl]
       [--yardstick HUMAN_SCORER.json] [--out PICTURE.json]

Why: until full combat options exist, our players attack with one creature or
with everything, and block at most one attacker with one creature. Labels from
those games may overrate wide boards of cheap creatures and underrate big or
defensive bodies. Run this on a scorer fitted before and one fitted after the
change (scorer_free.py), and compare the two pictures.

Weights are in logits per copy, minus the average nonland card (weighted by
how often the decks play it), and x 23.4 is win-rate points against the field.
1. Mean weight by class of card, 95% interval by bootstrap over cards.
2. Creatures only: weight ~ mana value dummies + power + toughness + keywords,
   cards weighted by the decks' play counts.
3. With --games / --decks (a scorer_free.py --table): how the real win rate of
   whole decks goes with the number of creatures, cheap creatures and
   high-toughness creatures, one kind at a time and all together. This is an
   association: decks with more creatures may also hold better cards.
--yardstick (17Lands, human games with full combat) is for comparison only: it
must never train an agent, a scorer or a reward. Its weights are rescaled to
the same spread first, because the two scorers' logits differ in size.
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_free import deck_counts, weights_of  # noqa: E402
from scorer_models import BASICS  # noqa: E402

KEYWORDS = ["Flying", "FirstStrike", "DoubleStrike", "Deathtouch", "Lifelink", "Vigilance", "Trample", "Haste", "Reach", "Defender", "Hexproof", "Indestructible", "Flash", "Menace"]


def card_table(names, entities):
    """Mana value, power, toughness (nan if none), creature flag and keywords, from the nets' card table (vocab.rs card_features)."""
    voc = {c: i + 1 for i, c in enumerate(sorted(names))}
    E = np.fromfile(entities, np.float32).reshape(len(names) + 2, -1)[[voc[c] for c in names], :40]
    pt = lambda col: np.where(E[:, col] > 0, np.round(E[:, col] * 6) - 1, np.nan)
    return {"mv": np.round(E[:, 0] * 8), "creature": (E[:, 10] > 0) & (E[:, 13] == 0), "land": E[:, 13] > 0, "power": pt(18), "tough": pt(19), "kw": E[:, 22:36] > 0}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scorer")
    ap.add_argument("--games", default=None)
    ap.add_argument("--decks", default=str(REPO / "mtg/data.nosync/bridge/decks0.jsonl"))
    ap.add_argument("--yardstick", default=None)
    ap.add_argument("--entities", default=str(REPO / "mtg/data.nosync/runs/bridge-play/entities.f32"))
    ap.add_argument("--out", default=None)
    a = ap.parse_args()
    cards = json.loads((REPO / "mtg/data.nosync/human/fdn-cards.json").read_text())
    names = sorted(c for c in cards if c not in BASICS) + list(BASICS)
    T = card_table(names, a.entities)
    M = deck_counts(a.decks, names).astype(np.float32)
    nb = np.array([c not in BASICS for c in names])
    freq = M.mean(0)
    use = nb & ~T["land"] & (freq > 0.01)                         # nonland cards the decks really play
    f = freq[use]
    mv, cre, P, H = T["mv"][use], T["creature"][use], T["power"][use], T["tough"][use]
    kw = T["kw"][use]

    def rel(path):
        w = weights_of(json.loads(Path(path).read_text()), names)[: nb.sum()]
        w = w[(~T["land"] & (freq > 0.01))[nb]]
        return w - np.average(w, weights=f)

    W = {"scorer": rel(a.scorer)}
    if a.yardstick:
        y = rel(a.yardstick)
        sd = lambda v: np.sqrt(np.average(v ** 2, weights=f))
        W["yardstick"] = y * sd(W["scorer"]) / sd(y)
        W["scorer - yardstick"] = W["scorer"] - W["yardstick"]
        print("correlation of the two sets of card weights: %.2f" % (np.average(W["scorer"] * W["yardstick"], weights=f) / sd(W["scorer"]) / sd(W["yardstick"])))
    body = cre & ~np.isnan(P) & ~np.isnan(H)
    big = body & (P >= 4) & (H >= 4)
    classes = [("all creatures", cre), ("noncreature spells", ~cre), ("creatures, mana value 1-2", cre & (mv <= 2)), ("creatures, mana value 3", cre & (mv == 3)), ("creatures, mana value 4", cre & (mv == 4)),
               ("creatures, mana value 5+", cre & (mv >= 5)), ("cheap small bodies (mv <= 3, power <= 2)", body & (mv <= 3) & (P <= 2)), ("toughness 4 or more", body & (H >= 4)),
               ("toughness at least power + 1", body & (H >= P + 1)), ("toughness at least power + 2", body & (H >= P + 2)), ("power above toughness", body & (P > H)), ("big bodies (4/4 or more)", big), ("flying creatures", cre & kw[:, 0]),
               ("reach or defender", cre & (kw[:, 8] | kw[:, 9]))]
    rng = np.random.default_rng(0)
    out = {"scorer": a.scorer, "yardstick": a.yardstick, "classes": {}, "regression": {}}
    print(f"\n{'class':44s} cards  copies/deck  " + "  ".join(f"{k:>22s}" for k in W) + "   (logits per copy, average nonland card = 0)")
    for tag, m in classes:
        k = np.flatnonzero(m)
        cells = {}
        for n_, w in W.items():
            bs = [np.average(w[j], weights=f[j]) for j in (k[rng.integers(0, len(k), len(k))] for _ in range(1000))]
            cells[n_] = [float(np.average(w[k], weights=f[k])), *map(float, np.percentile(bs, [2.5, 97.5]))]
        out["classes"][tag] = {"cards": len(k), "copies": float(f[k].sum()), **cells}
        print(f"{tag:44s} {len(k):5d}  {f[k].sum():11.2f}  " + "  ".join(f"{v[0]:+.3f} [{v[1]:+.3f},{v[2]:+.3f}]" for v in cells.values()))
    k = np.flatnonzero(body)
    cols = [("power", P[k]), ("toughness", H[k])] + [(x, kw[k, i].astype(float)) for i, x in enumerate(KEYWORDS) if kw[k, i].sum() >= 4]
    D = np.stack([np.clip(mv[k], 1, 6) == v for v in range(1, 7)], 1).astype(float)
    A = np.concatenate([D] + [c[:, None] for _, c in cols], 1)

    def wls(j, w):
        r = np.sqrt(f[k[j]])[:, None]
        return np.linalg.lstsq(np.concatenate([A[j] * r, 1e-3 * np.eye(A.shape[1])]), np.r_[w[k[j]] * r[:, 0], np.zeros(A.shape[1])], rcond=None)[0][6:]

    print(f"\ncreatures only ({len(k)} cards): weight ~ mana value + ...")
    for n_, w in W.items():
        c = wls(np.arange(len(k)), w)
        bs = np.array([wls(rng.integers(0, len(k), len(k)), w) for _ in range(1000)])
        lo, hi = np.percentile(bs, [2.5, 97.5], axis=0)
        out["regression"][n_] = {x: [float(c[i]), float(lo[i]), float(hi[i])] for i, (x, _) in enumerate(cols)}
        print(f"  {n_:20s} " + "  ".join(f"{x} {c[i]:+.3f} [{lo[i]:+.3f},{hi[i]:+.3f}]" for i, (x, _) in enumerate(cols[:4])))
    if a.games:
        g = np.load(a.games)
        q = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != g["s1"])
        i, r = np.r_[g["a"][q], g["b"][q]], np.r_[g["s0"][q] > 0, g["s1"][q] > 0].astype(float)
        n = np.bincount(i, minlength=len(M))
        win = np.bincount(i, r, minlength=len(M)) / np.maximum(n, 1)
        full = lambda m: (lambda v: (v.__setitem__(use, m), v)[1])(np.zeros(len(names), bool))
        counts = {"creatures": M[:, full(cre)].sum(1), "creatures of mana value 1-2": M[:, full(cre & (mv <= 2))].sum(1), "cheap small bodies": M[:, full(body & (mv <= 3) & (P <= 2))].sum(1),
                  "creatures with toughness 4+": M[:, full(body & (H >= 4))].sum(1), "big bodies (4/4+)": M[:, full(big)].sum(1)}
        ok = n > 10
        print(f"\nwhole decks, real games ({ok.sum()} decks, {q.sum()} games): win-rate points per extra card of each kind, one kind at a time")
        Z = np.stack([v[ok] for v in counts.values()], 1).astype(float)
        out["decks"] = {}
        for j, tag in enumerate(counts):
            x = Z[:, j]
            s1 = np.cov(x, win[ok])[0, 1] / x.var()
            e = win[ok] - win[ok].mean() - s1 * (x - x.mean())
            se = e.std() / x.std() / ok.sum() ** 0.5
            out["decks"][tag] = {"mean": float(x.mean()), "sd": float(x.std()), "points_per_card": float(100 * s1), "ci95": float(196 * se)}
            qs = np.quantile(x, [0.2, 0.8])
            print(f"  {tag:32s} mean {x.mean():5.2f} sd {x.std():.2f}   {100*s1:+.2f} +-{196*se:.2f} per card   win rate at the low / high fifth: {win[ok][x <= qs[0]].mean():.3f} / {win[ok][x >= qs[1]].mean():.3f}")
        # Together: a deck has about 23 spells, so each number is against a noncreature spell in the same slot.
        kinds = {"creature, mana value 1-2": cre & (mv <= 2), "creature, mana value 3": cre & (mv == 3), "creature, mana value 4": cre & (mv == 4), "creature, mana value 5+": cre & (mv >= 5),
                 "extra if toughness 4+": body & (H >= 4), "extra if flying": cre & kw[:, 0]}
        Z = np.stack([M[:, full(m)].sum(1)[ok] for m in kinds.values()] + [M[:, T["land"]].sum(1)[ok], np.ones(ok.sum())], 1).astype(float)
        c, *_ = np.linalg.lstsq(Z, win[ok], rcond=None)
        e = win[ok] - Z @ c
        se = np.sqrt(np.diag(np.linalg.inv(Z.T @ Z)) * e.var())
        out["decks_joint"] = {}
        print("  together, against a noncreature spell in the same slot (land count held fixed):")
        for j, tag in enumerate(kinds):
            out["decks_joint"][tag] = [float(100 * c[j]), float(196 * se[j])]
            print(f"    {tag:30s} {100*c[j]:+.2f} +-{196*se[j]:.2f}")
    if a.out:
        Path(a.out).write_text(json.dumps(out, indent=1))
        print("wrote", a.out)


if __name__ == "__main__":
    main()
