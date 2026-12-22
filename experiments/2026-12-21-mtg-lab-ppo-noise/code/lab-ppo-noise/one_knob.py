# Copied verbatim from mtg/data.nosync/lab/ppo-noise/one_knob.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Toy check: with Adam and gradients that are mostly noise, batch size,
passes, minibatch and learning rate act as ONE knob, heat = rate x passes /
sqrt(minibatch): it sets both the speed per game and the cost of the noise.
Averaging the weights breaks the tie; so does a less noisy gradient."""
import numpy as np
rng = np.random.default_rng(0)
D = 1500
h = np.r_[np.full(D // 2, .06), np.full(D // 2, .006)]  # fast and slow directions
SIG = 1.0  # noise of one game's gradient


def run(lr, E, mb, N, games, start=0.0, sig=SIG, avg=False):
    """N games per iteration, E passes, minibatches of mb games, Adam."""
    th = np.full(D, start); m = np.zeros(D); v = np.full(D, sig ** 2 / mb); t = 0
    S = N // mb; tail, k = np.zeros(D), 0; hist = []
    its = games // N
    for it in range(its):
        # the same N games each pass: group sums of fresh noise, reshuffled per pass
        x = rng.normal(0, sig, (N, D)).astype(np.float32)
        for e in range(E):
            p = rng.permutation(N)
            for s in range(S):
                g = h * th + x[p[s * mb:(s + 1) * mb]].mean(0)
                m = .9 * m + .1 * g; v = .999 * v + .001 * g * g
                th = th - lr * m / np.sqrt(v)
        c = .5 * (h * th * th)
        hist.append((c[:D // 2].sum(), c[D // 2:].sum()))
        if avg and it >= its // 2:
            tail += th; k += 1
    if avg:
        c = .5 * h * (tail / k) ** 2
        return c[:D // 2].sum(), c[D // 2:].sum()
    return np.array(hist)


print("setting                              heat   cost at rest   share of a far start left after 6,400 games (fast / slow)")
G = 48000
rows = [("base: rate 1, 3 passes, mb 8, batch 64", .01, 3, 8, 64), ("a third of the rate", .01 / 3, 3, 8, 64), ("1 pass", .01, 1, 8, 64),
        ("minibatch and batch x4", .01, 3, 32, 256), ("batch x4, same minibatch", .01, 3, 8, 256), ("rate x2, minibatch and batch x4", .02, 3, 32, 256)]
base = None
for name, lr, E, mb, N in rows:
    heat = lr * E / np.sqrt(mb)
    r = run(lr, E, mb, N, G)
    cost = r[len(r) // 3:].sum(1).mean()
    f = run(lr, E, mb, N, 6400, start=3.0)[-1] / np.array([.5 * .06 * 9 * D / 2, .5 * .006 * 9 * D / 2])
    base = base or (heat, cost)
    print(f"{name:38s} {heat / base[0]:.2f}   {cost / base[1]:.2f}          {np.sqrt(f[0]):.2f} / {np.sqrt(f[1]):.2f}")
a = sum(run(.01, 3, 8, 64, G, avg=True))
print(f"base, weights averaged over the last half: cost {a / base[1]:.2f}")
r = run(.01, 3, 8, 64, G, sig=.5); f = run(.01, 3, 8, 64, 6400, start=3.0, sig=.5)[-1] / np.array([.5 * .06 * 9 * D / 2, .5 * .006 * 9 * D / 2])
print(f"base, gradient noise halved (4x less variance): cost {r[len(r) // 3:].sum(1).mean() / base[1]:.2f}, far start left {np.sqrt(f[0]):.2f} / {np.sqrt(f[1]):.2f}")
