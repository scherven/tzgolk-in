# Copied verbatim from mtg/data.nosync/lab/ppo-noise/flatten.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Toy: PPO on pure noise (every action equally good). Does the update push the
policy one way on average? States share parameters; Adam, clip 0.2, passes
over the same batch, as in the run. A mean change of the average policy =
a push the noise itself makes."""
import numpy as np
rng = np.random.default_rng(1)
S, K = 4000, 3            # groups of states (one logit vector each), actions
base = np.log(np.array([.80, .15, .05]))


def softmax(z):
    z = z - z.max(-1, keepdims=True); e = np.exp(z)
    return e / e.sum(-1, keepdims=True)


def update(passes, lr, visits, mbs, clip=.2, seed=0):
    rng = np.random.default_rng(seed)
    th = np.tile(base, (S, 1)); th0 = th.copy()
    s = np.repeat(np.arange(S), visits); n = len(s)
    p0 = softmax(th)[0]
    a = rng.choice(K, n, p=p0); A = rng.normal(size=n); A -= A.mean()
    m = np.zeros_like(th); v = np.full_like(th, (p0 * (1 - p0) * visits / mbs)[None] + 1e-12); t = 0
    for _ in range(passes):
        o = rng.permutation(n)
        for i in range(mbs):
            k = o[i * n // mbs:(i + 1) * n // mbs]
            pi = softmax(th[s[k]])
            pa = pi[np.arange(len(k)), a[k]]
            r = pa / p0[a[k]]
            on = np.where(A[k] > 0, r < 1 + clip, r > 1 - clip)   # PPO's clip: no pull once past the edge
            w = on * r * A[k]
            g = -pi * w[:, None]; g[np.arange(len(k)), a[k]] += w
            G = np.zeros_like(th); np.add.at(G, s[k], g)
            m = .9 * m + .1 * G; v = .999 * v + .001 * G * G
            th = th + lr * m / (np.sqrt(v) + 1e-8)
    return th - th0, softmax(th)


H = lambda p: -(p * np.log(p)).sum(-1)
print("passes  rate   KL       mean change of the logits (common, rare, rarest)   entropy change: from the mean shift; total")
for passes, lr in ((1, .02), (3, .02), (3, .02 / 3), (6, .02)):
    d = [update(passes, lr, 20, 20, seed=q) for q in range(40)]
    D = np.concatenate([x for x, _ in d]); P = np.concatenate([p for _, p in d])
    mu, se = D.mean(0), D.std(0) / np.sqrt(len(D))
    p0 = softmax(base)
    kl = (p0 * (np.log(p0) - np.log(P))).sum(1).mean()
    print(f"{passes:4d}   {lr:.4f}  {kl:.4f}   " + "  ".join(f"{x:+.4f}+-{1.96 * s:.4f}" for x, s in zip(mu, se)) + f"    {H(softmax(base + mu)) - H(p0):+.4f}   {H(P).mean() - H(p0):+.4f}")
