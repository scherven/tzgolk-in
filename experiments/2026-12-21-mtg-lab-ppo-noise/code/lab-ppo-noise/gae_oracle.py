# Copied verbatim from mtg/data.nosync/lab/ppo-noise/gae_oracle.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Exact check (by enumeration) of which critics keep GAE unbiased.

One seat, two decisions, a hidden library of 3 cards. Decision 1: play a land
(0) or a cantrip that draws the top card at once (1). Then the turn's draw.
Decision 2 sees the hand. The reward depends on both actions, the cards drawn,
the card left on top and one hidden opponent card. The policy sees only its
hand. True gradient = derivative of the expected reward, by enumeration."""
import itertools
import numpy as np

rng = np.random.default_rng(0)
CARDS = 3
def softmax(z):
    e = np.exp(z - z.max()); return e / e.sum()

worst = {}
for trial in range(200):
    th1 = rng.normal(size=2)
    hands = sorted({tuple(sorted(l[:k])) for l in itertools.product(range(CARDS), repeat=3) for k in (1, 2)})
    th2 = {h: rng.normal(size=2) for h in hands}
    Rt = {}
    def reward(a1, a2, lib, opp):
        drawn = lib[:1 + a1]
        key = (a1, a2, tuple(sorted(drawn)), lib[1 + a1] if 1 + a1 < 3 else -1, opp)
        if key not in Rt: Rt[key] = rng.normal() * 2
        return Rt[key]
    p1 = softmax(th1)
    worlds = [(l, o, 1 / (CARDS ** 3 * 2)) for l in itertools.product(range(CARDS), repeat=3) for o in range(2)]
    # expected reward and all trajectories
    T = []
    for lib, opp, pw in worlds:
        for a1 in range(2):
            h = tuple(sorted(lib[:1 + a1])); p2 = softmax(th2[h])
            for a2 in range(2):
                T.append((lib, opp, a1, h, a2, pw * p1[a1] * p2[a2], reward(a1, a2, lib, opp)))
    def cond(key):
        n, d = {}, {}
        for t in T:
            k = key(t); n[k] = n.get(k, 0) + t[5] * t[6]; d[k] = d.get(k, 0) + t[5]
        return {k: n[k] / d[k] for k in n}
    # critics: value before decision 1 and before decision 2, as functions of what they see
    lib = lambda t: t[0]
    see = {
        "everything fixed (hand, opponent, library), exact": (lambda t: (t[0], t[1]), lambda t: (t[0], t[1], t[2], t[3])),
        "public (hand only), exact": (lambda t: 0, lambda t: (t[3],)),
        "blind at decision 2 (forgets the hand), exact": (lambda t: 0, lambda t: 0),
        "LEAK: decision 1 sees the cards drawn later": (lambda t: (t[3], t[1]), lambda t: (t[0], t[1], t[2], t[3])),
    }
    def grad(V1, V2, lam):
        g1, g2 = np.zeros(2), {h: np.zeros(2) for h in hands}
        for t in T:
            l, o, a1, h, a2, p, r = t
            v1, v2 = V1(t), V2(t)
            d1, d2 = v2 - v1, r - v2
            A1, A2 = d1 + lam * d2, d2
            e1 = -p1.copy(); e1[a1] += 1
            p2 = softmax(th2[h]); e2 = -p2; e2[a2] += 1
            g1 += p * A1 * e1; g2[h] += p * A2 * e2
        return np.concatenate([g1, *[g2[h] for h in hands]])
    true = grad(lambda t: 0, lambda t: 0, 1.0)
    for name, (k1, k2) in see.items():
        c1, c2 = cond(k1), cond(k2)
        for lam in (0.0, 0.8, 1.0):
            g = grad(lambda t: c1[k1(t)], lambda t: c2[k2(t)], lam)
            worst.setdefault((name, lam), []).append(np.abs(g - true).max() / np.abs(true).max())
    # everything, but the critic is wrong by a random error
    k1, k2 = see["everything fixed (hand, opponent, library), exact"]
    c1, c2 = cond(k1), cond(k2)
    e1 = {k: rng.normal() * .5 for k in c1}; e2 = {k: rng.normal() * .5 for k in c2}
    for lam in (0.0, 0.8, 1.0):
        g = grad(lambda t: c1[k1(t)] + e1[k1(t)], lambda t: c2[k2(t)] + e2[k2(t)], lam)
        worst.setdefault(("everything fixed, but wrong (sd 0.5)", lam), []).append(np.abs(g - true).max() / np.abs(true).max())
print(f"{'critic':55s} {'lambda':>6s}  bias / largest true gradient entry: mean, max over 200 random games")
for (n, l), x in worst.items():
    print(f"{n:55s} {l:6.1f}  {np.mean(x):9.2e} {np.max(x):9.2e}")
