#!/usr/bin/env python3
# Copied verbatim from mtg/tools/scorer_models.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How good can a deck scorer be? The noise ceiling, the additive scorer, and
richer ones, on decks the fit never saw (mtg/research/bridge2/02-scorer.md).

usage: python3.12 mtg/tools/scorer_models.py GAMES.npz DECKS.jsonl [--models bins,pairs,fm,sets,matchup]
       [--entities ENTITIES.f32] [--seeds 3]

GAMES.npz is a scorer_free.py --table (deck a, deck b, scores of a play run's
own games). Steps:
1. Every fifth deck is held out (fold 4), another fifth picks settings (fold 3).
2. The additive scorer (scorer_fit.py's form) is fitted on games between the
   other decks: P(a beats b) = sigma(s_a - s_b + c).
3. The true spread of deck strength V (variance of the win probability
   against the field) is the variance of the decks' mean results minus the
   binomial noise. Two decks then differ by a normal logit of variance
   2 sigma^2, which fixes the best log-loss gain and AUC any deck-only
   predictor can reach.
4. With ~100 games per deck, the additive scorer's mean error per deck is
   measured well enough to regress it on richer deck features:
     bins     counts at every mana value, creatures at every mana value,
              basics, colour pair, off-colour cards, lands against pips
     pairs    all card pairs (quadratic kernel ridge)
     fm       a rank-8 factorisation machine
     sets     a DeepSets net: sum of learned card vectors (from the rules
              table + a free vector per card) and the bins -> MLP
     matchup  antisymmetric colour x curve terms between the two decks
   Reported: extra log-loss gain on games between unseen decks, the
   noise-corrected correlation with true strength, and the share of the
   additive scorer's missing variance each one captures.

Takes a few minutes on 2 threads and about 2 GB. Its functions (features,
fit_bt, ceiling) are used by scorer_free.py.
"""
import argparse
import json
import os
import time
from pathlib import Path

os.environ.setdefault("VECLIB_MAXIMUM_THREADS", "2")
os.environ.setdefault("OMP_NUM_THREADS", "2")
import numpy as np

REPO = Path(__file__).resolve().parents[2]
BASICS = ("Plains", "Island", "Swamp", "Mountain", "Forest")
SHAPE = [("creatures", [9, 11, 13, 15, 17]), ("cheap", [3, 5, 7, 9]), ("expensive", [0, 2, 4, 6]), ("lands", [15, 16, 17])]
SLOPE = 0.234  # win probability per logit of deck strength against the field


# ---------------------------------------------------------------- features
def onehot(x, lo, hi):
    return np.eye(hi - lo + 1, dtype=np.float32)[np.clip(np.asarray(x).astype(int), lo, hi) - lo]


def card_arrays(names):
    cards = json.loads((REPO / "mtg/data.nosync/human/fdn-cards.json").read_text())
    c = [cards[str(n)] for n in names]
    return (np.array([bool(x["land"]) for x in c]), np.array([bool(x["creature"]) and not x["land"] for x in c]),
            np.array([x.get("mv", 0) for x in c]), np.array([x["colors"] for x in c]), np.array([str(n) in BASICS for n in names]))


def base_features(deck, names):
    """The current scorer's features (scorer_fit.features), from count rows."""
    land, cre, mv, col, basic = card_arrays(names)
    d = deck.astype(np.float32)
    cnt = {"creatures": d[:, cre].sum(1), "cheap": d[:, ~land & (mv <= 2)].sum(1), "expensive": d[:, ~land & (mv >= 5)].sum(1),
           "lands": d[:, land].sum(1)}
    ncol = sum((d[:, ~land & ((col >> k) & 1 == 1)].sum(1) > 0).astype(int) for k in range(5))
    parts = [d[:, ~basic], onehot(ncol, 0, 5)]
    for f, u in SHAPE:
        parts.append(onehot(np.searchsorted(u, cnt[f], side="left"), 0, len(u)))
    return np.concatenate(parts, 1)


def ext_features(deck, names):
    """Curve, land and colour structure as bins (nothing linear in the cards)."""
    land, cre, mv, col, basic = card_arrays(names)
    d = deck.astype(np.float32)
    parts = []
    for v in range(1, 8):
        m = ~land & ((mv == v) if v < 7 else (mv >= 7))
        parts.append(onehot(d[:, m].sum(1), 0, 9))
        parts.append(onehot(d[:, m & cre].sum(1), 0, 7))
    parts.append(onehot(d[:, basic].sum(1), 10, 18))
    parts.append(onehot(d[:, land & ~basic].sum(1), 0, 6))
    parts.append(onehot(d[:, cre].sum(1), 6, 23))
    per = np.stack([d[:, ~land & ((col >> k) & 1 == 1)].sum(1) for k in range(5)], 1)
    o = np.argsort(-per, 1, kind="stable")
    a, b = np.minimum(o[:, 0], o[:, 1]), np.maximum(o[:, 0], o[:, 1])
    parts.append(np.eye(25, dtype=np.float32)[a * 5 + b])                       # main colour pair
    parts.append(onehot(np.take_along_axis(per, o[:, 1:2], 1)[:, 0], 0, 12))    # cards of the second colour
    parts.append(onehot(np.take_along_axis(per, o[:, 2:3], 1)[:, 0], 0, 5))     # ... of the third
    gold = d[:, ~land & np.array([bin(int(x)).count("1") >= 2 for x in col])].sum(1)
    parts.append(onehot(gold, 0, 6))
    # Basics by colour (names end with the basics in WUBRG order) against the spells' colours.
    land_b = d[:, [i for i in range(len(names)) if basic[i]]]
    share_l = land_b / np.maximum(land_b.sum(1, keepdims=True), 1)
    share_s = per / np.maximum(per.sum(1, keepdims=True), 1)
    parts.append(onehot(np.floor(np.abs(share_l - share_s).sum(1) * 10), 0, 6))
    amv = (d[:, ~land] * mv[~land]).sum(1) / np.maximum(d[:, ~land].sum(1), 1)
    parts.append(onehot(np.floor((amv - 2) * 6), 0, 12))
    parts.append(onehot((d[:, ~land] >= 2).sum(1), 0, 8))
    parts.append(onehot((d[:, ~land] >= 3).sum(1), 0, 3))
    return np.concatenate(parts, 1)


# ---------------------------------------------------------------- fitting and scoring
def fit_bt(X, G, C=0.1, iters=10, chunk=200000, prior_w=None, prior_H=None):
    """L2 logistic regression on X[a] - X[b] + seat term; rows (a, b, y2, ..), draws (y2 = 1) dropped.
    C as in sklearn (penalty |w|^2 / 2C). prior_w / prior_H: a Gaussian prior from earlier evidence.
    Newton steps on summed blocks. -> weights, seat term, Hessian (penalty included)."""
    G = G[G[:, 2] != 1]
    y = (G[:, 2] // 2).astype(np.float64)
    k = X.shape[1]
    R = np.diag(np.append(np.full(k, 1.0 / C), 1e-6))
    th0 = np.zeros(k + 1)
    if prior_w is not None:
        R[:k, :k] += prior_H
        th0[:k] = np.linalg.solve(R[:k, :k], prior_H @ prior_w)
    th = th0.copy()
    with np.errstate(all="ignore"):  # Accelerate raises spurious float warnings in matmul
        for _ in range(iters):
            g = R @ (th - th0)
            H = R.copy()
            for c in range(0, len(G), chunk):
                s = slice(c, c + chunk)
                x = np.concatenate([(X[G[s, 0]] - X[G[s, 1]]).astype(np.float32), np.ones((len(G[s]), 1), np.float32)], 1)
                p = 1 / (1 + np.exp(-(x @ th.astype(np.float32)).astype(np.float64)))
                g += x.T @ (p - y[s]).astype(np.float32)
                xx = x * np.sqrt(p * (1 - p)).astype(np.float32)[:, None]
                H += (xx.T @ xx).astype(np.float64)
            d = np.linalg.solve(H, g)
            th -= d
            if np.abs(d).max() < 1e-5:
                break
    assert np.isfinite(th).all()
    return th[:-1], float(th[-1]), H


def sigmoid(x):
    return 1 / (1 + np.exp(-x))


def gain(d, y):
    """Log-loss gain over a coin flip per game (nats); d = predicted logit."""
    return np.log(2) - np.logaddexp(0, -(2 * y - 1) * d)


def auc(s, y):
    _, inv, c = np.unique(s, return_inverse=True, return_counts=True)
    r = (np.cumsum(c) - (c - 1) / 2.0)[inv]
    n1 = y.sum()
    n0 = len(y) - n1
    return float((r[y == 1].sum() - n1 * (n1 + 1) / 2) / (n1 * n0))


# ---------------------------------------------------------------- the ceiling
_X, _W = np.polynomial.hermite_e.hermegauss(61)
_W = _W / _W.sum()


def field_variance(sigma):
    """Variance over decks of the win probability against the field, deck logits ~ N(0, sigma^2)."""
    p = (sigmoid(sigma * _X[:, None] - sigma * _X[None, :]) * _W[None, :]).sum(1)
    return float(((p - 0.5) ** 2 * _W).sum())


def sigma_of(V):
    """The logit spread whose field variance is V."""
    from scipy.optimize import brentq
    return brentq(lambda s: field_variance(s) - V, 1e-4, 3.0) if V > 1e-8 else 0.0


def ceiling(tau):
    """Best (log-loss gain, AUC, accuracy) when the logit between two decks ~ N(0, tau^2) is known exactly."""
    x = np.linspace(-6, 6, 4001)
    w = np.exp(-x * x / 2)
    w /= w.sum()
    p = sigmoid(tau * x)
    g = np.log(2) + ((p * np.log(p) + (1 - p) * np.log(1 - p)) * w).sum()
    P, Q = p * w / (p * w).sum(), (1 - p) * w / ((1 - p) * w).sum()
    return float(g), float((P * (np.cumsum(Q) - Q / 2)).sum()), float((np.maximum(p, 1 - p) * w).sum())


# ---------------------------------------------------------------- the comparison
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("games")
    ap.add_argument("decks")
    ap.add_argument("--models", default="bins,pairs,fm,sets,matchup")
    ap.add_argument("--entities", default=str(REPO / "mtg/data.nosync/runs/bridge-play/entities.f32"))
    ap.add_argument("--seeds", type=int, default=3)
    a_ = ap.parse_args()
    from scorer_free import deck_counts
    from scipy.linalg import cho_factor, cho_solve
    t0 = time.time()
    cards = json.loads((REPO / "mtg/data.nosync/human/fdn-cards.json").read_text())
    names = sorted(c for c in cards if c not in BASICS) + list(BASICS)
    M = deck_counts(a_.decks, names)
    N, F = len(M), M.astype(np.float32)
    g = np.load(a_.games)
    k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != g["s1"])
    a, b, y = g["a"][k], g["b"][k], (g["s0"][k] > g["s1"][k]).astype(float)
    fold = np.arange(N) % 5
    tr, va, te = (np.flatnonzero(f) for f in (fold < 3, fold == 3, fold == 4))
    trva = np.r_[tr, va]
    X = base_features(M, names)
    m = (fold[a] < 4) & (fold[b] < 4)
    w, c, _ = fit_bt(X, np.stack([a[m], b[m], 2 * y[m]], 1).astype(np.int64), 0.1, 6)
    s = X @ w.astype(np.float32)
    e = y - sigmoid(s[a] - s[b] + c)
    i = np.r_[a, b]
    n = np.bincount(i, minlength=N).astype(float)
    raw = np.bincount(i, np.r_[y - .5, .5 - y], minlength=N) / n
    r = np.r_[e, -e]
    rb = np.bincount(i, r, minlength=N) / n                                       # the scorer's mean error per deck
    noise = (np.bincount(i, r * r, minlength=N) - n * rb ** 2) / (n - 1) / n
    V = raw[te].var() - (.25 / n[te]).mean()
    left = (rb[te] ** 2 - noise[te]).mean()
    cg, ca, cc = ceiling(sigma_of(V) * 2 ** .5)
    print(f"{N} decks, {len(y)} games ({n.mean():.0f} per deck). True sd of a deck's win probability {V**.5:.3f}; ceiling gain {cg:.4f}, auc {ca:.3f}, accuracy {cc:.3f}")
    print(f"variance the additive scorer misses on unseen decks: {left:.5f} of {V:.5f} ({left/V:.1%})", flush=True)
    both = (fold[a] == 4) & (fold[b] == 4)
    ba, bb, yy = a[both], b[both], y[both]
    g0 = gain(s[ba] - s[bb] + c, yy)

    def show(tag, dp):
        """dp: correction to each deck's win probability."""
        s2 = s + dp / SLOPE
        q = gain(s2[ba] - s2[bb] + c, yy)
        cap = 2 * rb[te] * dp[te] - dp[te] ** 2
        rt = np.cov(s2[te], raw[te])[0, 1] / (s2[te].std() * V ** .5)
        print(f"{tag:34s} gain {q.mean():.4f} (vs additive {(q-g0).mean():+.5f} +-{1.96*(q-g0).std()/len(q)**.5:.5f}) auc {auc(s2[ba]-s2[bb], yy):.4f} r {rt:.3f}"
              f"  captures {cap.mean()/left:.0%} +-{1.96*cap.std()/len(cap)**.5/left:.0%} of what is missed  ({time.time()-t0:.0f}s)", flush=True)

    def captured(p, idx):
        return (2 * rb[idx] * p - p * p).mean()

    show("additive", np.zeros(N))
    want = a_.models.split(",")
    XE = ext_features(M, names)
    XE = XE[:, XE[trva].sum(0) > 30]
    Z = ((XE - XE[trva].mean(0)) / (XE[trva].std(0) + 1e-6)).astype(np.float32)
    if "bins" in want:
        best = None
        for lam in (3e3, 1e4, 3e4):
            v = np.linalg.solve(Z[tr].T @ Z[tr] + lam * np.eye(Z.shape[1]), Z[tr].T @ rb[tr])
            best = max(best or (-1, 0), (captured(Z[va] @ v, va), lam))
        show("+ curve, land and colour bins", Z @ np.linalg.solve(Z[trva].T @ Z[trva] + best[1] * np.eye(Z.shape[1]), Z[trva].T @ rb[trva]))
    if "pairs" in want:
        Q = ((F - F[trva].mean(0)) / np.sqrt(F[trva].var(0) + .02)).astype(np.float32)
        for m_ in (3750, 7500, 15000):                                            # a learning curve in decks
            ia = trva[:m_]
            K = (Q[ia] @ Q[ia].T / Q.shape[1]) ** 2
            K[np.diag_indices(len(K))] += 10 * float(np.trace(K)) / len(ia)
            al = cho_solve(cho_factor(K, overwrite_a=True, check_finite=False), rb[ia].astype(np.float32), check_finite=False)
            show(f"+ all card pairs ({m_} decks)", np.concatenate([((Q[j:j + 4000] @ Q[ia].T / Q.shape[1]) ** 2) @ al for j in range(0, N, 4000)]))
    if "fm" in want or "sets" in want:
        import torch
        import torch.nn as nn
        torch.set_num_threads(2)
        voc = {x: j + 1 for j, x in enumerate(sorted(names))}
        ent = np.fromfile(a_.entities, np.float32).reshape(len(names) + 2, -1)[[voc[x] for x in names]]
        ent = ent[:, ent.std(0) > 0]
        U, S, _ = np.linalg.svd((ent - ent.mean(0)) / ent.std(0), full_matrices=False)
        E = torch.from_numpy((U[:, :64] * S[:64] / (U[:, :64] * S[:64]).std()).astype(np.float32))
        Ft, Zt, yt, wt = (torch.from_numpy(np.asarray(v, np.float32)) for v in (F, Z, rb * 40, n / n.mean()))

        class Sets(nn.Module):
            def __init__(self, d=48, h=96):
                super().__init__()
                self.P, self.V = nn.Linear(E.shape[1], d, bias=False), nn.Parameter(torch.randn(F.shape[1], d) * .1)
                self.phi = nn.Sequential(nn.Linear(d, d), nn.ReLU())
                self.net = nn.Sequential(nn.LayerNorm(d + Z.shape[1]), nn.Dropout(.1), nn.Linear(d + Z.shape[1], h), nn.ReLU(), nn.Dropout(.3), nn.Linear(h, 1))
                nn.init.zeros_(self.net[-1].weight)

            def forward(self, j):
                return self.net(torch.cat([Ft[j] @ self.phi(self.P(E) + self.V) / 6, Zt[j]], 1))[:, 0]

        class FM(nn.Module):
            def __init__(self, d=8):
                super().__init__()
                self.V, self.l, self.b = nn.Parameter(torch.randn(F.shape[1], d) * .05), nn.Parameter(torch.zeros(F.shape[1])), nn.Parameter(torch.zeros(1))

            def forward(self, j):
                q = Ft[j] @ self.V
                return .5 * (q * q - (Ft[j] ** 2) @ (self.V ** 2)).sum(1) + Ft[j] @ self.l + self.b

        for tag, make in (("fm", FM), ("sets", Sets)):
            if tag not in want:
                continue
            outs = []
            for seed in range(a_.seeds):
                torch.manual_seed(seed)
                net = make()
                opt, T, best = torch.optim.AdamW(net.parameters(), lr=2e-3, weight_decay=1.0), torch.from_numpy(tr), (-1e9, None)
                for _ in range(25):
                    net.train()
                    p = T[torch.randperm(len(T))]
                    for j in p.split(512):
                        loss = (wt[j] * (net(j) - yt[j]) ** 2).mean()
                        opt.zero_grad()
                        loss.backward()
                        opt.step()
                    net.eval()
                    with torch.no_grad():
                        o = net(torch.arange(N)).numpy() / 40
                    sh = max(0.0, (o[va] * rb[va]).mean() / max((o[va] ** 2).mean(), 1e-12))  # shrink to the best scale on fold 3
                    best = max(best, (captured(sh * o[va], va), sh * o), key=lambda t: t[0])
                outs.append(best[1])
            show({"fm": "+ factorisation machine, rank 8", "sets": "+ DeepSets on card vectors"}[tag], np.mean(outs, 0))
    if "matchup" in want:
        land, cre, mv, col, _ = card_arrays(names)
        nl = ~land
        u = np.concatenate([np.stack([F[:, nl & ((col >> j) & 1 == 1)].sum(1) for j in range(5)], 1),
                            np.stack([(F[:, nl] * mv[nl]).sum(1) / F[:, nl].sum(1), F[:, cre].sum(1), F[:, nl & (mv <= 2)].sum(1), F[:, nl & (mv >= 5)].sum(1), F[:, land].sum(1)], 1)], 1)
        u = ((u - u.mean(0)) / u.std(0)).astype(np.float32)
        iu = np.triu_indices(u.shape[1], 1)
        phi = lambda j: u[a[j]][:, iu[0]] * u[b[j]][:, iu[1]] - u[b[j]][:, iu[0]] * u[a[j]][:, iu[1]]
        A, v = 3e3 * np.eye(len(iu[0])), np.zeros(len(iu[0]))
        for j in np.array_split(np.flatnonzero(m), max(1, m.sum() // 100000)):
            x = phi(j)
            p = sigmoid(s[a[j]] - s[b[j]] + c)
            A += (x * (p * (1 - p))[:, None]).T @ x
            v += x.T @ e[j]
        th = np.linalg.solve(A, v)
        j = np.flatnonzero(~m)
        d0 = s[a[j]] - s[b[j]] + c
        q = gain(d0 + phi(j) @ th, y[j]) - gain(d0, y[j])
        print(f"{'+ matchup (colours x curve)':34s} vs additive {q.mean():+.5f} +-{1.96*q.std()/len(q)**.5:.5f} on {len(j)} games with an unseen deck")


if __name__ == "__main__":
    main()
