#!/usr/bin/env python3
"""Deck strength fitted on human games (17Lands game data, CC BY 4.0).

    MTG_FORMAT=set:FDN target.nosync/release/mtg-17l cards > /tmp/fdn-cards.json
    python3.12 train/human_deck_strength.py \
        --games data.nosync/17lands/game_data_public.FDN.PremierDraft.csv.gz \
        --cards /tmp/fdn-cards.json --holdout-from 2024-12-06 --holdout-every 20 \
        --out data.nosync/human/fdn-deck-model.json

One row per game: the human's maindeck and whether they won. Logistic
regression (L2):

    P(win) = σ( s(D) + δ·on_play + β·skill + b )
    s(D)   = Σ_card count·w_card + w_colors[#colours] + Σ_g w_g[bin_g(D)]

Support: the 2nd–98th percentile of each shape feature (and of the spell
count) over fitted decks. Humans build sensible decks, so the bins only know
what happens inside that range; DeckModel's builder keeps its decks inside
it, and the model is never asked about a deck no human would build.

The shape groups g (SHAPE below) bin counts over the deck: creatures,
cheap spells (mana value ≤ 2), expensive spells (≥ 5) and lands (basics plus
nonbasic lands). Card weights are linear, so without these a deck of the 23
best cards by weight would score well whatever its curve; the bins let the
data say what 7 six-drops or 30 lands cost.

`skill` is the drafter's game win rate bucket (17Lands; centred, with a
missing flag) and `on_play` is play/draw: both are controls, so card weights
measure the deck, not who drafted it or the die roll. Opponents are unknown;
their average strength is absorbed into b. #colours counts the colours in the
mana costs of the deck's nonland cards (as `ai/src/deck_model.rs` does, from
`mtg-17l cards`). Creature types come from that file when it has them, else
from 17Lands' cards.csv (--types).

The split is the pick import's (`mtg-17l picks`): a draft is held out if it
started on or after --holdout-from or its id hashes (FNV-1a 64) into the
1-in---holdout-every slice. Held-out games are never fitted; the report gives
their log loss and AUC for: controls only, controls + cards.

Output (read by DeckModel::load): model.weights {card: w, "#lands": 0},
model.colors {"0".."5": w}, model.shape [{feature, upper, w}], model.delta, decks {i: {"s": s}} for a field of
held-in decks, diagnostics. Progress is kept: the parsed matrix is cached
next to --out (.npz), so a rerun skips parsing.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path

import numpy as np
import pandas as pd
from scipy import sparse
from sklearn.linear_model import LogisticRegression
from sklearn.metrics import log_loss, roc_auc_score

BASICS = ("Plains", "Island", "Swamp", "Mountain", "Forest")

# Shape groups: feature name and the inclusive upper bound of each bin (the
# last bin is open). ai/src/deck_model.rs computes the same features.
SHAPE = [
    ("creatures", [9, 11, 13, 15, 17]),
    ("cheap", [3, 5, 7, 9]),
    ("expensive", [0, 2, 4, 6]),
    ("lands", [15, 16, 17]),
]


def bins(x: np.ndarray, upper: list) -> np.ndarray:
    return np.searchsorted(np.array(upper), x, side="left")


def card_flags(names: list, cards: dict, types: Path | None):
    """Per 17Lands column name: nonland creature, mana value ≤ 2, ≥ 5 (nonland), land."""
    tl = {}
    if types and types.exists():
        import csv
        for r in csv.DictReader(types.open()):
            tl.setdefault(r["name"], r["types"])
    cre, cheap, exp, land = (np.zeros(len(names)) for _ in range(4))
    for i, n in enumerate(names):
        c = cards[n]
        if c.get("land"):
            land[i] = 1
            continue
        is_cre = c["creature"] if "creature" in c else "Creature" in tl.get(n, "")
        cre[i] = float(is_cre)
        cheap[i] = float(c.get("mv", 0) <= 2)
        exp[i] = float(c.get("mv", 0) >= 5)
    return {"creatures": cre, "cheap": cheap, "expensive": exp, "land": land}


def fnv(s: str) -> int:
    h = 0xcbf29ce484222325
    for b in s.encode():
        h ^= b
        h = (h * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return h


def parse(games: Path, cards: dict, cutoff: str, every: int, cache: Path):
    if cache.exists():
        z = np.load(cache, allow_pickle=True)
        return (sparse.csr_matrix((z["d"], z["i"], z["p"]), shape=tuple(z["shape"])), z["names"].tolist(),
                z["basics"], z["ncol"], z["ctrl"], z["y"], z["test"])
    head = pd.read_csv(games, nrows=0).columns
    deck_cols = [c for c in head if c.startswith("deck_")]
    names = [c[5:] for c in deck_cols]
    keep = [i for i, n in enumerate(names) if n in cards and not cards[n]["basic"]]
    basic_idx = [i for i, n in enumerate(names) if n in BASICS]
    unknown = [n for n in names if n not in cards]
    if unknown:
        print(f"{len(unknown)} 17Lands names not in the format's cards (ignored): {unknown[:8]}")
    masks = np.array([cards.get(n, {}).get("colors", 0) if not cards.get(n, {}).get("land", False) else 0
                      for n in names], dtype=np.int64)
    use = ["draft_id", "draft_time", "on_play", "won", "user_game_win_rate_bucket"] + deck_cols
    X_parts, basics, ncol, ctrl, y, test = [], [], [], [], [], []
    for k, ch in enumerate(pd.read_csv(games, usecols=use, chunksize=50000)):
        D = ch[deck_cols].to_numpy(dtype=np.int16)
        X_parts.append(sparse.csr_matrix(D[:, keep].astype(np.float32)))
        basics.append(D[:, basic_idx].sum(1))
        present = D > 0
        m = np.zeros(len(D), dtype=np.int64)
        for j in np.nonzero(masks)[0]:
            m |= np.where(present[:, j], masks[j], 0)
        ncol.append(np.array([bin(x).count("1") for x in m]))
        sk = ch["user_game_win_rate_bucket"].to_numpy(dtype=float)
        miss = np.isnan(sk)
        ctrl.append(np.stack([ch["on_play"].astype(float).to_numpy(), np.where(miss, 0, sk - 0.55), miss.astype(float)], 1))
        y.append(ch["won"].astype(float).to_numpy())
        ids, times = ch["draft_id"].astype(str).to_numpy(), ch["draft_time"].astype(str).to_numpy()
        test.append(np.array([(t >= cutoff) or (every > 0 and fnv(d) % every == 0) for d, t in zip(ids, times)]))
        print(f"  {(k + 1) * 50000} games parsed", flush=True)
    X = sparse.vstack(X_parts).tocsr()
    out = (X, [names[i] for i in keep], np.concatenate(basics), np.concatenate(ncol), np.concatenate(ctrl),
           np.concatenate(y), np.concatenate(test))
    tmp = cache.with_name(cache.stem + ".tmp.npz")
    np.savez(tmp, d=X.data, i=X.indices, p=X.indptr, shape=np.array(X.shape), names=np.array(out[1], dtype=object),
             basics=out[2], ncol=out[3], ctrl=out[4], y=out[5], test=out[6])
    os.replace(tmp, cache)
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--games", type=Path, required=True)
    ap.add_argument("--cards", type=Path, required=True)
    ap.add_argument("--holdout-from", default="2024-12-06")
    ap.add_argument("--holdout-every", type=int, default=20)
    ap.add_argument("--l2", type=float, default=1.0, help="inverse of sklearn's C per game (C = 1/(l2))")
    ap.add_argument("--field", type=int, default=3000)
    ap.add_argument("--types", type=Path, default=Path("data.nosync/17lands/cards.csv"),
                    help="17Lands cards.csv, for creature types when --cards lacks them")
    ap.add_argument("--out", type=Path, required=True)
    a = ap.parse_args()
    cards = json.loads(a.cards.read_text())
    X, names, basics, ncol, ctrl, y, test = parse(a.games, cards, a.holdout_from, a.holdout_every,
                                                  a.out.with_suffix(".cache.npz"))
    C1 = sparse.csr_matrix(np.eye(6, dtype=np.float32)[np.minimum(ncol, 5)])
    fl = card_flags(names, cards, a.types)
    feats = {"creatures": X @ fl["creatures"], "cheap": X @ fl["cheap"], "expensive": X @ fl["expensive"],
             "lands": basics + X @ fl["land"]}
    feats["spells"] = np.asarray(X.sum(1)).ravel() - X @ fl["land"]
    fit = ~test
    support = {g: [int(np.percentile(v[fit], 2)), int(np.percentile(v[fit], 98))] for g, v in feats.items()}
    shape_cols, shape_idx = [], []
    for g, upper in SHAPE:
        b = bins(feats[g], upper)
        shape_idx.append(b)
        shape_cols.append(sparse.csr_matrix(np.eye(len(upper) + 1, dtype=np.float32)[b]))
    full = sparse.hstack([X, C1, *shape_cols, sparse.csr_matrix(ctrl)]).tocsr()
    tr, te = ~test, test
    print(f"games: {tr.sum()} fit, {te.sum()} held out; {len(names)} cards")
    base = LogisticRegression(C=1.0, max_iter=200).fit(ctrl[tr], y[tr])
    m = LogisticRegression(C=1.0 / a.l2, max_iter=2000).fit(full[tr], y[tr])
    p0, p1 = base.predict_proba(ctrl[te])[:, 1], m.predict_proba(full[te])[:, 1]
    diag = {
        "fit_games": int(tr.sum()), "heldout_games": int(te.sum()),
        "heldout_logloss_controls": round(log_loss(y[te], p0), 5), "heldout_logloss_cards": round(log_loss(y[te], p1), 5),
        "heldout_auc_controls": round(roc_auc_score(y[te], p0), 4), "heldout_auc_cards": round(roc_auc_score(y[te], p1), 4),
    }
    w = m.coef_[0]
    n = len(names)
    wc, wcol = w[:n], w[n:n + 6]
    k = n + 6
    shape_w = []
    for (g, upper), b in zip(SHAPE, shape_idx):
        shape_w.append(w[k:k + len(upper) + 1])
        k += len(upper) + 1
    wctrl = w[k:]
    s_all = X @ wc + wcol[np.minimum(ncol, 5)] + sum(sw[b] for sw, b in zip(shape_w, shape_idx))
    rng = np.random.default_rng(0)
    field_idx = rng.choice(np.nonzero(tr)[0], size=min(a.field, int(tr.sum())), replace=False)
    # Held-out check of S: does a higher s mean more wins, controls aside?
    diag["heldout_auc_s_only"] = round(roc_auc_score(y[te], s_all[te]), 4)
    order = np.argsort(-wc)
    out = {
        "source": "17Lands public game data (CC BY 4.0) " + a.games.name,
        "model": {"weights": {**{names[i]: float(wc[i]) for i in range(n)}, "#lands": 0.0},
                  "colors": {str(k): float(wcol[k]) for k in range(6)},
                  "shape": [{"feature": g, "upper": upper, "w": [float(x) for x in sw]}
                            for (g, upper), sw in zip(SHAPE, shape_w)],
                  "support": support,
                  "delta": float(wctrl[0]), "skill": float(wctrl[1]), "intercept": float(m.intercept_[0])},
        "diagnostics": diag,
        "decks": {str(i): {"s": float(s_all[i])} for i in field_idx},
        "top_cards": [[names[i], round(float(wc[i]), 4)] for i in order[:25]],
        "bottom_cards": [[names[i], round(float(wc[i]), 4)] for i in order[-15:]],
    }
    tmp = a.out.with_suffix(".tmp")
    tmp.write_text(json.dumps(out, indent=1))
    os.replace(tmp, a.out)
    print(json.dumps({"diagnostics": diag, "colors": out["model"]["colors"], "shape": out["model"]["shape"],
                      "support": support,
                      "delta": out["model"]["delta"],
                      "top": out["top_cards"][:12], "bottom": out["bottom_cards"][-8:]}, indent=1))


if __name__ == "__main__":
    main()
