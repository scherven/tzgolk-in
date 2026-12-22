# Copied verbatim from mtg/data.nosync/lab/ppo-noise/noise_model.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""The noise-cloud model of the plateau, fitted to the distances between the
run's checkpoints (kl_drift.npz) and tied to win rate by the averaged nets'
arenas. A checkpoint = centre + noise in two kinds of directions, each pulled
back at its own rate (Ornstein-Uhlenbeck):
    KL(net t, net t+gap) = sum_i 2 s_i (1 - exp(-gap / tau_i))
s_i: KL of one checkpoint from the centre, tau_i: iterations to forget.
Predicts what averaging, a lower learning rate or a bigger batch would win
back IF the centre itself does not move."""
import numpy as np
from scipy.optimize import curve_fit
z = np.load("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/ppo-noise/kl_drift.npz")
its, KL = z["its"], z["KL"]
late = np.flatnonzero(its >= 1060)
def pairs(ks):
    g = [(its[b] - its[a], (KL[a, b] + KL[b, a]) / 2) for i, a in enumerate(ks) for b in ks[i + 1:]]
    return np.array(g, float).T
D = lambda t, a1, t1, a2, t2: a1 * (1 - np.exp(-t / t1)) + a2 * (1 - np.exp(-t / t2))
def fit(ks):
    g, k = pairs(ks)
    p, _ = curve_fit(D, g, k, [.3, 35, .3, 500], bounds=([.02, 5, .02, 120], [1, 119, 2, 3000]), maxfev=50000)
    return p
p = fit(late)
J = np.array([fit(np.delete(late, i)) for i in range(len(late))])
n = len(late)
se = np.sqrt((n - 1) / n * ((J - J.mean(0)) ** 2).sum(0))
print("fit: 2s1 %.3f tau1 %.0f  2s2 %.3f tau2 %.0f" % tuple(p), " jackknife sd", se.round(3))
rho = lambda T, tau: 2 * tau / T * (1 - tau / T * (1 - np.exp(-T / tau)))  # share of the variance left after averaging T iterations
def removed(p, T):
    return p[0] / 2 * (1 - rho(T, p[1])) + p[2] / 2 * (1 - rho(T, p[3]))
obs = [(900, 2.48, 1.19), (190, 1.12, 1.12)]  # arenas of averages against c08: iterations covered, points, 95%
w = np.array([1 / (c / 1.96) ** 2 for _, _, c in obs]); x = np.array([removed(p, T) for T, _, _ in obs]); y = np.array([g for _, g, _ in obs])
h = (w * x * y).sum() / (w * x * x).sum(); hs = 1.96 / np.sqrt((w * x * x).sum())
print(f"points per unit of KL from the centre: {h:.1f} +- {hs:.1f} (treating the two arenas as independent)")
print(f"noise KL one iteration adds: {p[0] / p[1] + p[2] / p[3]:.4f}   (measured on independent updates: 0.0105)")
tot = h * (p[0] + p[2]) / 2
print(f"cost of the noise at a checkpoint: {tot:.1f} points (fast {h * p[0] / 2:.1f}, slow {h * p[2] / 2:.1f}); averaging i1060-i1960 leaves {tot - h * removed(p, 900):.1f}")
print("\nIF the centre stands still: points over c08 after N thousand games, starting at c08")
def run(sched, k, N, start=1.0):
    """sched(frac) = learning rate factor; k = minibatch and batch factor. -> points won back"""
    s = np.array([p[0], p[2]]) / 2; tau = np.array([p[1], p[3]]); v = s * start; T = N / k
    m = int(T); 
    for i in range(m):
        t = sched(i / m)
        kap = np.minimum(1, t * np.sqrt(k) / tau)     # pull back per iteration (Adam: signal per step grows with sqrt(batch))
        v = v * (1 - kap) ** 2 + (2 / tau) * s * t ** 2  # noise per iteration: learning rate squared, same step size whatever the batch
    return h * (s.sum() - v.sum())
opts = {"as now": (lambda f: 1, 1), "learning rate 1e-4": (lambda f: 1 / 3, 1), "learning rate 3e-5": (lambda f: .1, 1),
        "3e-4 -> 3e-5 (exponential)": (lambda f: .1 ** f, 1), "batch and minibatch x4": (lambda f: 1, 4), "batch and minibatch x16": (lambda f: 1, 16)}
Ns = (100, 300, 1000, 3000)
print(f"{'':32s}" + "".join(f"{N:>8d}k" for N in Ns))
for name, (sc, k) in opts.items():
    print(f"{name:32s}" + "".join(f"{run(sc, k, N):>9.1f}" for N in Ns))
print(f"{'as now, average of all nets':32s}" + "".join(f"{h * removed(p, N):>9.1f}" for N in Ns))
print(f"{'cost paid by a single net, now':32s}{tot:>9.1f}")
def better(c, N):  # a gradient with c times less noise variance: same Adam step, sqrt(c) more pull
    s = np.array([p[0], p[2]]) / 2; tau = np.array([p[1], p[3]]); v = s.copy()
    for _ in range(N):
        v = v * (1 - np.minimum(1, np.sqrt(c) / tau)) ** 2 + (2 / tau) * s
    return h * (s.sum() - v.sum())
for c in (1.5, 2, 4):
    print(f"{f'gradient noise variance / {c}':32s}" + "".join(f"{better(c, N):>9.1f}" for N in Ns))
