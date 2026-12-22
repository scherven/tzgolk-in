#!/usr/bin/env python3
# Copied verbatim from mtg/tools/net_drift.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Is a training run still going somewhere, or only wandering? Splits the
movement of a run's saved nets into drift (steps that agree with each other)
and diffusion (steps that do not), per window of iterations and layer group.

usage: python3.12 mtg/tools/net_drift.py RUN_DIR [--every 10]
              [--edges 0,200,600,1000,1960] [--out GRAM.npz] [--gram-only]

With d_i the weight change over one checkpoint interval, a pure random walk has
<d_i, d_j> = 0 for i != j, and a steady drift v has <d_i, d_j> = |v|^2. So
  drift^2   = mean <d_i, d_j> over pairs at least 2 intervals apart
              (neighbours also share Adam's momentum),
  diffusion = mean |d_i|^2 - drift^2.
"share" is the part of the window's net squared displacement that is drift.
Intervals are 95%, from leaving out one interval at a time.

Only inner products are kept (OUT, default RUN_DIR/net-drift-EVERY.npz; it is
rebuilt when the list of checkpoints has changed), one tensor at a time, saved
after each: Ctrl-C or a kill loses at most one tensor, and the same command
goes on from there.
"""
import argparse
import glob
import os
import re
import signal
import sys
from pathlib import Path

import numpy as np


def group(k):
    for heads, name in ((("ent1", "ent_out", "ent_ctx", "ent_act"), "card table"), (("sparse",), "card ids"),
                        (("stem",), "stem"), (("blocks", "ln_f"), "trunk"), (("policy",), "policy ids"),
                        (("act",), "policy features")):
        if k.startswith(heads):
            return name
    return "value"


def save(out, **kw):
    tmp = str(out) + ".tmp.npz"
    np.savez(tmp, **kw)
    os.replace(tmp, out)


def gram(run, every, out):
    from safetensors import safe_open
    fs = {int(re.search(r"i(\d+)\.safetensors$", f).group(1)): f for f in glob.glob(str(run / "nets/i*.safetensors"))}
    its = np.array(sorted(i for i in fs if i % every == 0))
    if (np.diff(its) != every).any():
        sys.exit(f"checkpoints are missing: {its[np.flatnonzero(np.diff(its) != every)]}")
    G, n0, done = {}, {}, []
    if out.exists():
        z = np.load(out)
        if len(z["its"]) == len(its) and (z["its"] == its).all():
            G = {str(g): z["G"][i] for i, g in enumerate(z["groups"])}
            n0 = {str(g): float(z["n0"][i]) for i, g in enumerate(z["groups"])}
            done = [str(t) for t in z["done"]] if "done" in z else None
    if done is None:                     # finished file of an older version
        return
    h = [safe_open(fs[i], "np") for i in its]
    for k in h[0].keys():
        if k in done:
            continue
        g, sh = group(k), h[0].get_slice(k).get_shape()
        per = int(np.prod(sh[1:])) if len(sh) > 1 else 1
        step = max(1, 150_000 // per)
        for r in range(0, sh[0], step):
            M = np.stack([x.get_slice(k)[r:min(r + step, sh[0])].astype(np.float32).ravel() for x in h])
            if r == 0:
                part, norm = np.zeros((len(its), len(its))), 0.0
            norm += float((M[0].astype(np.float64) ** 2).sum())
            M -= M[0].copy()
            with np.errstate(all="ignore"):
                part += (M @ M.T).astype(np.float64)
        G[g] = G.get(g, 0) + part
        n0[g] = n0.get(g, 0) + norm
        done.append(k)
        save(out, its=its, groups=np.array(list(G)), G=np.stack([G[x] for x in G]), n0=np.array([n0[x] for x in G]), done=np.array(done))


def window(G, lo, hi, gap=2):
    d = np.zeros((hi - lo, len(G)))
    i = np.arange(hi - lo)
    d[i, lo + i], d[i, lo + i + 1] = -1, 1
    with np.errstate(all="ignore"):
        J = d @ G @ d.T
    n = len(J)
    a, b = np.triu_indices(n, gap)
    off, step2 = J[a, b], np.diag(J).mean()
    v2 = off.mean()
    jk = np.array([off[(a != k) & (b != k)].mean() for k in range(n)])
    se = np.sqrt((n - 1) / n * ((jk - jk.mean()) ** 2).sum())
    share = v2 * n * n / (v2 * n * n + max(step2 - v2, 0) * n)
    return step2, v2, 1.96 * se, np.diag(J, 1).mean() / step2, share


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("run", type=Path)
    ap.add_argument("--every", type=int, default=10)
    ap.add_argument("--edges", default="")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--gram-only", action="store_true")
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    out = a.out or a.run / f"net-drift-{a.every}.npz"
    gram(a.run, a.every, out)
    if a.gram_only:
        return
    z = np.load(out)
    its, Gs, names = z["its"], z["G"], [str(g) for g in z["groups"]]
    e = [int(x) for x in a.edges.split(",")] if a.edges else list(range(0, int(its[-1]) + 1, max(a.every * 10, int(its[-1]) // 10)))
    tot = Gs.sum(0)
    print(f"|start| {np.sqrt(z['n0'].sum()):.1f}, |end - start| {np.sqrt(tot[-1, -1]):.1f}; drift^2/step^2 in thousandths, +-95%")
    print(f"{'window':>12s} {'step':>6s} {'lag1':>6s} {'drift':>15s} {'share':>6s} | " + " ".join(f"{n:>15s}" for n in names))
    for lo, hi in zip(e[:-1], e[1:]):
        s2, v2, ci, l1, sh = window(tot, lo // a.every, hi // a.every)
        row = []
        for G in Gs:
            q = window(G, lo // a.every, hi // a.every)
            row.append(f"{1000 * q[1] / q[0]:7.1f} +-{1000 * q[2] / q[0]:5.1f}")
        print(f"i{lo:5d}-{hi:5d} {np.sqrt(s2):6.2f} {l1:+6.3f} {1000 * v2 / s2:7.1f} +-{1000 * ci / s2:5.1f} {sh:6.2f} | " + " ".join(row))


if __name__ == "__main__":
    main()
