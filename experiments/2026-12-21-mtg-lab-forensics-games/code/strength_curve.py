#!/usr/bin/env python3
# Copied verbatim from mtg/tools/strength_curve.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""A free strength curve for a 2-player PPO run, from the training games it
already played against its own past nets. No extra games are needed.

usage: python3.12 mtg/tools/strength_curve.py RUN_DIR [--past-every 10]
              [--knots 0,50,100,200,...] [--boot 60] [--max-iter N] [--out FILE]

In iteration t, a share of the games (ppo.py --past-prob) is played against one
past net j, drawn uniformly from the saved nets {0, past_every, ...} below t.
The log does not say which j it was, so the likelihood of iteration t's wins is
averaged over all of them:  P(k_t) = mean_j Binomial(k_t | n_t, sigma(s_t - s_j)),
with s piecewise linear between knots. Intervals: bootstrap over iterations.
On simulated runs with no gain after iteration 1,000 it reports no gain (mean
-1 Elo, spread 8), so differences under about 15 Elo are noise at 1,000
games per iteration.

Per-iteration counts are cached in OUT.npz (default RUN_DIR/strength-curve)
every 50 files; Ctrl-C or a kill loses at most those, and a rerun, also of a
run that has grown since, reads only what is new. OUT.json holds the curve.
"""
import argparse
import glob
import json
import os
import re
import signal
import struct
import sys
from pathlib import Path

import numpy as np


def games(path):
    """(policies, scores) of each game in a selfplay log, without replaying it."""
    import zstandard
    with open(path, "rb") as f:
        buf = zstandard.ZstdDecompressor().stream_reader(f).read()
    i = 0
    while i < len(buf):
        n = buf[i + 8]
        pol = tuple(buf[i + 9:i + 9 + n])
        i += 9 + n + 8
        i += 4 + 2 * struct.unpack_from("<I", buf, i)[0]
        yield pol, struct.unpack_from(f"<{n}f", buf, i)
        i += 4 * n


def counts(run, cache, max_iter):
    done = {}
    if cache.exists():
        done = {int(r[0]): (int(r[1]), int(r[2])) for r in np.load(cache)["rows"]}

    def save():
        tmp = str(cache) + ".tmp.npz"
        np.savez(tmp, rows=np.array([[t, n, k] for t, (n, k) in sorted(done.items())], np.int64).reshape(-1, 3))
        os.replace(tmp, cache)

    files = {int(re.search(r"i(\d+)\.bin", f).group(1)): f for f in glob.glob(str(run / "games/i*.bin.zst"))}
    new = [t for t in sorted(files) if t not in done and (not max_iter or t <= max_iter)]
    try:
        for c, t in enumerate(new):
            n = k = 0
            for pol, sc in games(files[t]):
                if len(pol) == 2 and sum(p == 1 for p in pol) == 1 and sc[0] != sc[1]:
                    n += 1
                    k += (sc[0] > sc[1]) == (pol[0] == 0)
            done[t] = (n, k)
            if c % 50 == 49:
                save()
    finally:
        if new:
            save()
    return {t: v for t, v in done.items() if not max_iter or t <= max_iter}


def fit_curve(rows, knots, every, boot, seed=0):
    from scipy.optimize import minimize
    ts = np.array(sorted(t for t, (n, _) in rows.items() if n and t > 0))
    n, k = (np.array([rows[t][c] for t in ts], float) for c in (0, 1))
    W = lambda x: np.stack([np.interp(x, knots, e) for e in np.eye(len(knots))], 1)
    pool = [np.arange(0, t, every) for t in ts]
    m = np.array([len(p) for p in pool])
    start = np.r_[0, np.cumsum(m)[:-1]]
    row = np.repeat(np.arange(len(ts)), m)
    DW = (W(ts)[row] - W(np.concatenate(pool)))[:, 1:]

    def nll(x, w):
        e = DW @ x
        lp = k[row] * e - n[row] * np.logaddexp(0, e)
        mx = np.maximum.reduceat(lp, start)
        ex = np.exp(lp - mx[row])
        su = np.add.reduceat(ex, start)
        g = (w[row] * ex / su[row] * (k[row] - n[row] / (1 + np.exp(-e)))) @ DW
        return -(w * (mx + np.log(su) - np.log(m))).sum(), -g

    def one(w):
        return np.r_[0, minimize(nll, np.zeros(len(knots) - 1), args=(w,), jac=True, method="L-BFGS-B").x] * 400 / np.log(10)

    rng = np.random.default_rng(seed)
    with np.errstate(all="ignore"):
        return one(np.ones(len(ts))), np.array([one(rng.multinomial(len(ts), np.ones(len(ts)) / len(ts)).astype(float)) for _ in range(boot)])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("run", type=Path)
    ap.add_argument("--past-every", type=int, default=10)
    ap.add_argument("--knots", default="")
    ap.add_argument("--boot", type=int, default=60)
    ap.add_argument("--max-iter", type=int, default=0)
    ap.add_argument("--out", type=Path)
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    out = a.out or a.run / "strength-curve"
    rows = counts(a.run, Path(str(out) + ".npz"), a.max_iter)
    last = max(rows)
    kn = [float(x) for x in a.knots.split(",")] if a.knots else [0, 50, 100, 200, *range(400, last, 200)]
    kn = sorted({x for x in kn if x < last} | {float(last)})
    s, B = fit_curve(rows, np.array(kn, float), a.past_every, a.boot)
    ci = np.percentile(B, [2.5, 97.5], axis=0)
    print(f"{sum(n for n, _ in rows.values())} games against past nets, {len(rows)} iterations\n{'iteration':>9s}  {'Elo over the start net':>28s}  {'gain since the last knot':>28s}")
    for i, x in enumerate(kn):
        g = "" if i == 0 else f"{s[i] - s[i - 1]:+7.1f} [{np.percentile(B[:, i] - B[:, i - 1], 2.5):+6.1f}, {np.percentile(B[:, i] - B[:, i - 1], 97.5):+6.1f}]"
        print(f"{int(x):9d}  {s[i]:10.1f} [{ci[0, i]:6.1f}, {ci[1, i]:6.1f}]  {g:>28s}")
    Path(str(out) + ".json").write_text(json.dumps({"knots": kn, "elo": s.tolist(), "lo": ci[0].tolist(), "hi": ci[1].tolist()}))


if __name__ == "__main__":
    main()
