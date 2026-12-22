#!/usr/bin/env python3
"""A deck scorer from games that cost nothing: the play layer's own training
games. Every one of them is a game between two known decks, so the logs are
labels (mtg/research/bridge2/02-scorer.md: they are at least as good as the purpose-made ones).

usage: python3.12 mtg/tools/scorer_free.py OUT.json --run RUN_DIR --decks DECKS.jsonl
       [--iters LO HI] [--half 0|1] [--prior SCORER.json --prior-games N|auto] [--table GAMES.npz] [--bins]

RUN_DIR/games/iNNNNN.bin.zst are the logs of a mtg-play PPO run; DECKS.jsonl
is the MTG_HUMAN_DECKS file it ran with (the deal number picks the two decks,
PlayGame::new). The tool first checks on 2,000 games that every card the
actions name is in one of the two decks, and stops if not: that is how the
bridge run's stale deck file was found.

Model: the scorer_fit.py form, so mtg-ai loads OUT.json as MTG_DECK_MODEL.
P(a beats b) = sigma(s_a - s_b + c), self-play games only, L2 with C = 0.1.
--prior pulls the weights towards another scorer, as if it came with N games
of evidence (use the last cycle's scorer to accumulate evidence over cycles).
"auto" tries several N and keeps the one that predicts games of decks outside
the fit best. Use it: labels by an older player can hurt. The bridge run's 818k
pre-run games made the scorer worse at full weight (-0.0031 +-0.0011 nats), and
any change of what the players may do (full combat) makes all old labels old.
--half 0 / --half 1 uses every second game. Train the drafter on one half's
scorer and judge it with the other's (scorer_judge.py): a drafter exploits the
luck in its own reward, so that reward cannot judge it.
--bins also fits finer count bins (every mana value, lands, colours) and
reports what they add; they are not written (the Rust side has no such term).

Every fifth deck is held out. Reported on held-out decks: log-loss gain over
a coin, AUC, the true spread of deck strength (noise removed), the ceiling
that spread allows, and the noise-corrected correlation r of the scorer with
true strength. --table keeps the parsed games (deck a, deck b, iteration,
policies, scores), and is reused if it exists.
"""
import argparse
import json
import os
import struct
import sys
import time
from pathlib import Path

os.environ.setdefault("VECLIB_MAXIMUM_THREADS", "2")
os.environ.setdefault("OMP_NUM_THREADS", "2")
import numpy as np

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import SHAPE, BASICS, auc, base_features, ceiling, ext_features, fit_bt, gain, sigma_of  # noqa: E402


def pair_of(deal, n):
    """The two decks of a deal (PlayGame::new in mtg/ai/src/play.rs)."""
    a = (deal % np.uint64(n)).astype(np.int64)
    b = ((a.astype(np.uint64) + np.uint64(1) + (deal // np.uint64(n)) % np.uint64(n - 1)) % np.uint64(n)).astype(np.int64)
    return a, b


def read_log(f):
    """One log file -> [(deal, policies, actions, scores)]."""
    import zstandard
    buf = zstandard.ZstdDecompressor().stream_reader(open(f, "rb")).read()
    i, out = 0, []
    while i < len(buf):
        deal, n = struct.unpack_from("<QB", buf, i)
        i += 9
        pol = tuple(buf[i:i + n])
        i += n
        _, na = struct.unpack_from("<QI", buf, i)
        i += 12
        act = np.frombuffer(buf, "<u2", na, i)
        i += 2 * na
        out.append((deal, pol, act, struct.unpack_from("<%df" % n, buf, i)))
        i += 4 * n
    return out


def deck_counts(path, names):
    col = {c: i for i, c in enumerate(names)}
    rows = [json.loads(l)["deck"] for l in open(path)]
    M = np.zeros((len(rows), len(names)), np.uint8)
    for r, d in enumerate(rows):
        for c in d:
            M[r, col[c]] += 1
    return M


def check_decks(files, M, names):
    """Share of the cards named by actions that are in the two decks the deal picks."""
    voc = {c: i + 1 for i, c in enumerate(sorted(names))}           # the nets' card ids
    V = np.zeros((len(M), len(names) + 1), bool)
    V[:, [voc[c] for c in names]] = M > 0
    ok = tot = 0
    for f in files:
        for deal, _, act, _ in read_log(f)[:500]:
            a, b = pair_of(np.array([deal], np.uint64), len(M))
            c = np.unique((act[act >= 64] - 64) // 8)
            c = c[(c > 0) & (c <= len(names))]
            ok += int((V[a[0]] | V[b[0]])[c].sum())
            tot += len(c)
    return ok / max(tot, 1)


def load_games(run, M, names, table=None):
    if table and Path(table).exists():
        return dict(np.load(table))
    files = sorted((Path(run) / "games").glob("i*.bin.zst"))
    share = min(check_decks([f], M, names) for f in (files[0], files[len(files) // 2], files[-1], files[len(files) // 4]))
    print(f"cards named by actions that are in the two decks: {share:.4f}")
    if share < 0.999:
        sys.exit("this deck file is not the one the run used (or not for all of it)")
    rows = [(d, int(f.name[1:6]), p[0], p[1], s[0], s[1]) for f in files for d, p, _, s in read_log(f)]
    a, b = pair_of(np.array([r[0] for r in rows], np.uint64), len(M))
    R = np.array([r[1:] for r in rows], np.float32)
    g = dict(a=a.astype(np.int32), b=b.astype(np.int32), it=R[:, 0].astype(np.int32), pa=R[:, 1].astype(np.int8), pb=R[:, 2].astype(np.int8), s0=R[:, 3], s1=R[:, 4])
    if table:
        np.savez(table, **g)
    return g


def weights_of(model, names):
    """A scorer file's weights in base_features order."""
    m = model["model"]
    by = {x["feature"]: x["w"] for x in m.get("shape", [])}
    w = [m["weights"].get(c, 0.0) for c in names if c not in BASICS] + [m["colors"].get(str(k), 0.0) for k in range(6)]
    for f, u in SHAPE:
        w += by.get(f, [0.0] * (len(u) + 1))
    return np.array(w)


def report(tag, s, c, G, test, N):
    """Held-out numbers of scores s: games between two test decks for the gain, all games of test decks for the rest."""
    a, b, y = G[:, 0], G[:, 1], G[:, 2] / 2.0
    tt = test[a] & test[b]
    d = s[a[tt]] - s[b[tt]] + c
    q = gain(d, y[tt])
    i, r = np.r_[a, b], np.r_[y - 0.5, 0.5 - y]
    n = np.bincount(i, minlength=N)
    m = np.bincount(i, r, minlength=N) / np.maximum(n, 1)
    k = np.flatnonzero(test & (n > 10))
    V = m[k].var() - (0.25 / n[k]).mean()
    rt = np.cov(s[k], m[k])[0, 1] / (s[k].std() * V ** 0.5)
    g, au, acc = ceiling(sigma_of(V) * 2 ** 0.5)
    out = {"games": int(tt.sum()), "gain": float(q.mean()), "ci95": float(1.96 * q.std() / len(q) ** 0.5), "auc": auc(d, y[tt]), "r_true": float(rt),
           "sd_true_win_prob": float(V ** 0.5), "ceiling_gain": g, "ceiling_auc": au}
    print(f"{tag:26s} gain {out['gain']:.4f} +-{out['ci95']:.4f} auc {out['auc']:.4f}  r with true strength {rt:.3f}   (ceiling gain {g:.4f}, auc {au:.4f}; true sd {V**.5:.3f}; {tt.sum()} games)", flush=True)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--run", required=True)
    ap.add_argument("--decks", required=True)
    ap.add_argument("--iters", type=int, nargs=2, default=(0, 10**9))
    ap.add_argument("--half", type=int, choices=(0, 1), default=None)
    ap.add_argument("--prior", default=None)
    ap.add_argument("--prior-games", default="auto", help="a number, or auto")
    ap.add_argument("--table", default=None)
    ap.add_argument("--bins", action="store_true")
    ap.add_argument("--C", type=float, default=0.1)
    a = ap.parse_args()
    t0 = time.time()
    cards = json.loads((REPO / "mtg/data.nosync/human/fdn-cards.json").read_text())
    names = sorted(c for c in cards if c not in BASICS) + list(BASICS)
    M = deck_counts(a.decks, names)
    g = load_games(a.run, M, names, a.table)
    k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != g["s1"]) & (g["it"] >= a.iters[0]) & (g["it"] < a.iters[1])
    if a.half is not None:
        k &= np.arange(len(k)) % 2 == a.half
    G = np.stack([g["a"][k], g["b"][k], np.where(g["s0"][k] > g["s1"][k], 2, 0)], 1).astype(np.int64)
    X = base_features(M, names)
    test = np.arange(len(M)) % 5 == 4
    tr = G[~test[G[:, 0]] & ~test[G[:, 1]]]
    print(f"{len(M)} decks, {len(G)} self-play games ({len(tr)} between training decks), {time.time()-t0:.0f}s", flush=True)
    prior, tried = None, None
    if a.prior:
        w0 = weights_of(json.loads(Path(a.prior).read_text()), names)
        rows = np.random.default_rng(0).choice(len(tr), min(100000, len(tr)), replace=False)
        x = X[tr[rows, 0]] - X[tr[rows, 1]]
        with np.errstate(all="ignore"):
            H1 = (x.T @ x).astype(float) * 0.25 / len(rows)  # what one such game would tell
        if a.prior_games == "auto":
            va = np.arange(len(M)) % 5 == 3
            v0, v1 = va[tr[:, 0]], va[tr[:, 1]]
            fitg, vg = tr[~v0 & ~v1], tr[v0 | v1]
            tried, best = [], None
            for n in (0, 3e3, 1e4, 3e4, 1e5, 3e5, 1e6):
                w, c, _ = fit_bt(X, fitg, a.C, 6, prior_w=w0 if n else None, prior_H=H1 * n if n else None)
                s = X @ w.astype(np.float32)
                q = gain(s[vg[:, 0]] - s[vg[:, 1]] + c, vg[:, 2] / 2.0)
                base = q if n == 0 else base
                tried.append({"prior_games": n, "gain": float(q.mean()), "vs_none": float((q - base).mean()), "ci95": float(1.96 * (q - base).std() / len(q) ** 0.5)})
                print(f"  prior worth {n:9.0f} games: gain {q.mean():.5f}  vs no prior {(q-base).mean():+.5f} +-{tried[-1]['ci95']:.5f}  ({len(vg)} games with a deck outside the fit)", flush=True)
                if best is None or q.mean() > best[0]:
                    best = (q.mean(), n)
            a.prior_games = best[1]
        a.prior_games = float(a.prior_games)
        print(f"prior {a.prior} counts as {a.prior_games:.0f} games")
        prior = (w0, H1 * a.prior_games) if a.prior_games > 0 else None
    fit = lambda x, games: fit_bt(x, games, a.C, 6, prior_w=prior and prior[0], prior_H=prior and prior[1])
    w, c, _ = fit(X, tr)
    rep = {"additive": report("additive", X @ w.astype(np.float32), c, G, test, len(M))}
    if a.prior:
        rep["prior"] = report("the prior scorer", X @ w0.astype(np.float32), 0.0, G, test, len(M))
        rep["prior_games_tried"] = tried
    if a.bins:
        XB = np.concatenate([X, ext_features(M, names)], 1)
        wb, cb, _ = fit_bt(XB, tr, a.C, 6)
        rep["additive + finer bins"] = report("additive + finer bins", XB @ wb.astype(np.float32), cb, G, test, len(M))
    w, c, _ = fit(X, G)  # the scorer that is written uses every deck
    s = X @ w.astype(np.float32)
    nb = [x for x in names if x not in BASICS]
    shape, o = [], len(nb) + 6
    for f_, u in SHAPE:
        shape.append({"feature": f_, "upper": u, "w": [float(x) for x in w[o:o + len(u) + 1]]})
        o += len(u) + 1
    support = json.loads(Path(a.prior).read_text())["model"].get("support") if a.prior else {
        "creatures": [10, 19], "cheap": [6, 15], "expensive": [0, 7], "lands": [16, 17], "spells": [23, 25]}  # the bridge run's build limits
    field = s[np.random.default_rng(0).permutation(len(s))[:3000]]
    out = {"source": {"kind": "scorer_free", "run": str(a.run), "decks": str(a.decks), "games_fit": len(G), "half": a.half, "C": a.C, "prior": a.prior, "prior_games": a.prior_games},
           "model": {"weights": {x: float(w[i]) for i, x in enumerate(nb)}, "colors": {str(j): float(w[len(nb) + j]) for j in range(6)}, "shape": shape, "support": support, "intercept": float(c)},
           "diagnostics": rep, "decks": {str(i): {"s": float(v)} for i, v in enumerate(field)}}
    Path(a.out).write_text(json.dumps(out))
    print(f"wrote {a.out} ({time.time()-t0:.0f}s)")


if __name__ == "__main__":
    main()
