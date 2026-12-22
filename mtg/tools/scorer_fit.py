#!/usr/bin/env python3
"""Fit a deck scorer on our own games (scorer_gen.py batches) and compare it
with the 17Lands deck model on held-out games, for a set that has one.

usage: python3.12 mtg/tools/scorer_fit.py GEN_DIR [GEN_DIR...] [--set FDN]
       [--out MODEL.json] [--report REPORT.json] [--C 1.0]

The scorer has the deck model's form, so mtg-ai loads it unchanged
(MTG_DECK_MODEL): s(D) = sum of card weights + colour-count weight + shape
weights (creatures / cheap / expensive / lands bins). It is fitted as
Bradley-Terry on games: P(deck a beats deck b) = sigma(s_a - s_b + c),
L2-regularised logistic regression on feature differences. The deck shapes the
builder may use (`support`) come from these same decks (deck_shapes.py).

Held out: every 10th batch (its decks and games are never fitted). Reported
on the held-out games, for the fitted scorer at 10/30/100% of the training
batches and for the 17Lands model (its s difference, one scale fitted on the
training games): log loss, AUC, and the log-loss gain over a coin flip.
"""
import argparse, json, sys
from pathlib import Path
import numpy as np
from sklearn.linear_model import LogisticRegression
from sklearn.metrics import log_loss, roc_auc_score

REPO = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(REPO / "mtg/tools"), str(REPO / "mtg/train")]
import set_files  # noqa: E402
from deck_shapes import allowed  # noqa: E402
from human_deck_strength import SHAPE, bins  # noqa: E402

BASICS = ("Plains", "Island", "Swamp", "Mountain", "Forest")


def load(dirs):
    pools, games = [], []
    for g in dirs:
        for d in sorted(Path(g).glob("b*/done")):
            b = d.parent
            off = len(pools)
            bid = int(b.name[1:])
            for line in (b / "pools.jsonl").open():
                q = json.loads(line); q["batch"] = bid; pools.append(q)
            for line in (b / "games.jsonl").open():
                x = json.loads(line)
                if x["win_a"] != 0.5:
                    games.append((x["a"] + off, x["b"] + off, x["win_a"], bid))
    return pools, np.array(games, dtype=np.int64).reshape(-1, 4)


def features(pools, cards):
    names = sorted(c for c, v in cards.items() if not v.get("basic") and c not in BASICS)
    col = {c: i for i, c in enumerate(names)}
    nC = len(names)
    groups = [(f, u) for f, u in SHAPE]
    width = nC + 6 + sum(len(u) + 1 for _, u in groups)
    X = np.zeros((len(pools), width), np.float32)
    for r, q in enumerate(pools):
        cnt = {"creatures": 0, "cheap": 0, "expensive": 0, "lands": 0}
        mask = 0
        for c in q["deck"]:
            v = cards.get(c)
            if v is None:
                continue
            if v.get("land"):
                cnt["lands"] += 1
            else:
                mask |= v["colors"]
                cnt["creatures"] += int(bool(v.get("creature")))
                cnt["cheap"] += int(v.get("mv", 0) <= 2)
                cnt["expensive"] += int(v.get("mv", 0) >= 5)
            if c in col:
                X[r, col[c]] += 1
        X[r, nC + min(bin(mask).count("1"), 5)] = 1
        o = nC + 6
        for f, u in groups:
            X[r, o + int(bins(np.array([cnt[f]]), u)[0])] = 1
            o += len(u) + 1
    return X, names, groups


def human_s(X, names, groups, model):
    m = model["model"]
    w = np.array([m["weights"].get(n, 0.0) for n in names] + [m["colors"].get(str(k), 0.0) for k in range(6)], np.float32)
    ws = []
    by = {g["feature"]: g["w"] for g in m.get("shape", [])}
    for f, u in groups:
        ws += by.get(f, [0.0] * (len(u) + 1))
    return X @ np.concatenate([w, np.array(ws, np.float32)])


def score(p, y):
    return {"log_loss": round(float(log_loss(y, p)), 5), "gain_vs_coin": round(float(np.log(2) - log_loss(y, p)), 5),
            "auc": round(float(roc_auc_score(y, p)), 4), "games": int(len(y))}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("dirs", nargs="+")
    ap.add_argument("--set", default="FDN", help="set code, or a format as MTG_FORMAT writes it")
    ap.add_argument("--out", default=None)
    ap.add_argument("--report", default=None)
    ap.add_argument("--C", type=float, default=1.0)
    ap.add_argument("--holdout-every", type=int, default=10, help="batch b is held out if b %% N == N - 1")
    a = ap.parse_args()
    cards = set_files.cards(a.set)
    human = set_files.human(a.set, "deck-model.json")
    pools, G = load(a.dirs)
    strange = {c for q in pools for c in q["deck"]} - set(cards)
    if strange:
        sys.exit(f"{len(strange)} cards of these decks are not in {set_files.fmt(a.set)} ({', '.join(sorted(strange)[:3])}, ...): another --set?")
    X, names, groups = features(pools, cards)
    hold = G[:, 3] % a.holdout_every == a.holdout_every - 1
    tr, te = G[~hold], G[hold]
    print(f"{len(pools)} decks, {len(G)} decided games ({len(tr)} fit, {len(te)} held out)", flush=True)
    rep = {"decks": len(pools), "games_fit": int(len(tr)), "games_heldout": int(len(te))}
    D = lambda g: X[g[:, 0]] - X[g[:, 1]]
    if human:
        # 17Lands deck model: its s difference, one scale (and the seat term) fitted on the fit games.
        hs = human_s(X, names, groups, json.loads(human.read_text()))
        hd = lambda g: (hs[g[:, 0]] - hs[g[:, 1]])[:, None]
        lr = LogisticRegression(C=1e6).fit(hd(tr), tr[:, 2])
        rep["17lands_model"] = {**score(lr.predict_proba(hd(te))[:, 1], te[:, 2]), "scale": float(lr.coef_[0, 0])}
    seat = LogisticRegression(C=1e6).fit(np.zeros((len(tr), 1)), tr[:, 2])
    rep["seat_only"] = score(np.full(len(te), seat.predict_proba(np.zeros((1, 1)))[0, 1]), te[:, 2])
    batches = np.unique(tr[:, 3])
    rng = np.random.default_rng(0)
    rep["fitted"] = {}
    final = None
    for frac in (0.1, 0.3, 1.0):
        keep = rng.permutation(batches)[: max(1, int(round(frac * len(batches))))]
        t = tr[np.isin(tr[:, 3], keep)]
        m = LogisticRegression(C=a.C, max_iter=2000).fit(D(t), t[:, 2])
        # Memorisation check: the same scores on the games it was fitted on.
        # A large gap (fit much better than held out) means it is learning the
        # particular decks, not what makes decks win.
        fit = score(m.predict_proba(D(t))[:, 1], t[:, 2])
        rep["fitted"][f"{frac:.1f}"] = score(m.predict_proba(D(te))[:, 1], te[:, 2]) | {
            "games_fit": int(len(t)), "fit_gain_vs_coin": fit["gain_vs_coin"], "fit_auc": fit["auc"]}
        print(frac, rep["fitted"][f"{frac:.1f}"], flush=True)
        final = m
    print("17lands", rep.get("17lands_model", "none for this set"), "seat", rep["seat_only"], flush=True)
    if a.report:
        Path(a.report).write_text(json.dumps(rep, indent=1))
    if a.out:
        w = final.coef_[0]
        nC = len(names)
        shape, o = [], nC + 6
        for f, u in groups:
            shape.append({"feature": f, "upper": u, "w": [float(x) for x in w[o:o + len(u) + 1]]}); o += len(u) + 1
        s = X @ w
        field = s[rng.permutation(len(s))[:3000]]
        out = {"source": {"kind": "scorer_fit", "format": set_files.fmt(a.set), "dirs": a.dirs, "C": a.C, "games_fit": int(len(tr))},
               "model": {"weights": {n: float(w[i]) for i, n in enumerate(names)},
                         "colors": {str(k): float(w[nC + k]) for k in range(6)},
                         "shape": shape, "support": allowed((q["deck"] for q in pools), cards), "intercept": float(final.intercept_[0])},
               "diagnostics": rep,
               "decks": {str(i): {"s": float(v)} for i, v in enumerate(field)}}
        Path(a.out).write_text(json.dumps(out))
        print("wrote", a.out)


if __name__ == "__main__":
    main()
