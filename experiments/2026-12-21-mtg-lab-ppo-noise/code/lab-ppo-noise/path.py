# Copied verbatim from mtg/data.nosync/lab/ppo-noise/path.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""The run's path as policies: every saved net on the same 16k decisions
(c08's self-play), as 2*sqrt(probability) vectors, so half a squared distance
~ KL. Then: noise and drift per 10-iteration step by window, how fast the run
approached where it ended, and the cloud on the plateau.
usage: path.py [collect]   (collect needs the gpu lane; the rest is seconds)"""
import sys, os
from pathlib import Path
import numpy as np
REPO = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(REPO / "mtg/tools"))
OUT = REPO / "mtg/data.nosync/lab/ppo-noise/path.npz"
if "collect" in sys.argv:
    from ppo_noise import *  # noqa
    from safetensors.torch import load_file
    dev = device()
    its = [i for i in range(0, 1961, 10) if (RUN / f"nets/i{i:05d}.safetensors").exists()]
    m = load_net(str(RUN / "nets/i01960.safetensors"), dev)
    ch = Chunk(REPO / "mtg/data.nosync/lab/sp-c08/c000", m.spec, dev)
    rows = np.sort(np.random.default_rng(3).choice(ch.n, 16384, replace=False))
    H, ent = [], []
    for i in its:
        m.load_state_dict(load_file(str(RUN / f"nets/i{i:05d}.safetensors")), strict=False)
        out = []
        with torch.no_grad():
            for k in range(0, len(rows), 4096):
                lp, mask, _ = ch.fwd(m, rows[k:k + 4096])
                out.append(lp[mask])
        lp = torch.cat(out).cpu().numpy().astype(np.float64)
        ent.append(-(np.exp(lp) * lp).sum() / len(rows))
        H.append((2 * np.exp(lp / 2) / np.sqrt(len(rows))).astype(np.float32))
        if i % 200 == 0:
            print(i, flush=True)
    np.savez(str(OUT) + ".tmp.npz", its=its, H=np.stack(H), ent=ent, nlegal=ch.b["nlegal"][rows], kind=ch.b["kind"][rows])
    os.replace(str(OUT) + ".tmp.npz", OUT)
z = np.load(OUT)
its, H, ent = z["its"], z["H"].astype(np.float64), z["ent"]
at = {int(i): k for k, i in enumerate(its)}
D = np.diff(H, axis=0)
G = D @ D.T
print("per 10 iterations: step = half squared length (KL units); drift share = mean product of different steps (1-9 apart) / mean squared step")
print("window        step    entropy   drift share (+-95% over blocks)   product of neighbours / step")
for lo, hi in ((0, 50), (50, 100), (100, 200), (200, 400), (400, 600), (600, 800), (800, 1000), (1000, 1200), (1200, 1400), (1400, 1600), (1600, 1800), (1800, 1960)):
    k = np.arange(lo // 10, hi // 10)
    g = G[np.ix_(k, k)]
    d = np.diag(g).mean()
    near = np.array([g[i, i + 1] for i in range(len(k) - 1)])
    blocks = [k[i:i + 5] for i in range(0, len(k) - 4, 5)]
    # all pairs up to 9 apart
    iu = [(i, j) for i in range(len(k)) for j in range(i + 1, min(len(k), i + 10))]
    p = np.array([g[i, j] for i, j in iu])
    jk = []
    for b in range(len(k)):
        jk.append(np.mean([x for x, (i, j) in zip(p, iu) if b not in (i, j)]))
    se = np.sqrt((len(k) - 1) / len(k) * ((np.array(jk) - np.mean(jk)) ** 2).sum())
    print(f"{lo:4d}-{hi:4d}   {d / 2:.4f}   {ent[at[lo]]:.3f}   {100 * p.mean() / d:+6.2f}% +- {100 * 1.96 * se / d:.2f}   {near.mean() / d:+.3f} +- {1.96 * near.std() / np.sqrt(len(near)) / d:.3f}")
late = H[at[1500]:].mean(0)
u = late - H[0]
L2 = (u ** 2).sum()
print(f"start to the late centre (i1500-1960 averaged): KL-like distance {L2 / 2:.3f}")
print("share of the way, 100-iteration averages; distance of that average from the late centre (noise of the averages not removed)")
for lo in range(0, 1500, 100):
    w = H[at[lo]:at[lo] + 10]
    a = w.mean(0)
    # split halves (odd, even) give an unbiased squared distance up to their shared slow noise
    h1, h2 = w[::2].mean(0), w[1::2].mean(0)
    print(f"  i{lo}-{lo + 90}: {((a - H[0]) @ u) / L2:.3f}   dist {((h1 - late) @ (h2 - late)) / 2:.4f}")
print("each saved early net: share of the way:", {i: round(float((H[at[i]] - H[0]) @ u / L2), 3) for i in (10, 20, 30, 50, 70, 100, 150, 200, 300, 400, 600, 800, 1000)})
print("gap: mean half squared distance on the plateau (i1060+), then in i200-i1000")
for gap in (10, 20, 50, 100, 200, 400, 800):
    f = lambda a, b: np.mean([((H[at[i]] - H[at[i + gap]]) ** 2).sum() / 2 for i in range(a, b - gap + 1, 10)]) if b - a >= gap else float("nan")
    print(f"  {gap:4d}: {f(1060, 1960):.4f}   {f(200, 1000):.4f}")
