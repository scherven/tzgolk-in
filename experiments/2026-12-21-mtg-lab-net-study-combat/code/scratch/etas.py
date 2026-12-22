"""How much could c08 gain on blocks (or attacks) by leaning on the judge's scores? By step size, off-policy, 5,000 test games."""
import sys
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np, torch
import net_study_combat as C
kind, which = sys.argv[1], sys.argv[2:]
m = C.Moves(kind, [n for n, _ in C.chunks()][18:], torch.device("cpu"))
_, gi = np.unique(m.game, return_inverse=True); G = gi.max() + 1
W = np.random.default_rng(3).multinomial(G, np.full(G, 1 / G), size=2000).astype(np.float64)
mine = m.off + m.act; p = np.exp(m.lp)
print(kind, len(m.v), "decisions,", m.n_games, "games")
for w in which:
    q = np.mean([np.load(C.DIR / "q" / f"{kind}{w}-s{s}.npz")["q"].astype(np.float64) for s in range(3)], 0)
    top = np.repeat(np.maximum.reduceat(q, m.off), m.count)
    for eta in (4, 8, 16, 32, 64, 1e4):
        lw = m.lp + eta * (q - top)
        z = np.add.reduceat(np.exp(lw), m.off)
        ratio = np.exp(lw[mine] - m.lp[mine]) / z
        new = np.exp(lw) / np.repeat(z, m.count)
        kl = np.add.reduceat(new * (np.log(np.maximum(new, 1e-300)) - m.lp), m.off)
        out = []
        for d in ((m.v2 - m.v), (m.y - m.v)):
            x = (ratio - 1) * d
            b = (W @ np.bincount(gi, x, G)) * 25 / m.n_games
            out.append("%+.2f [%+.2f, %+.2f]" % (x.sum() * 25 / m.n_games, *np.percentile(b, [2.5, 97.5])))
        # the judge's own estimate of the gain
        own = (np.add.reduceat((new - p) * q, m.off)).sum() * 25 / m.n_games
        print("%-16s eta %6g  KL %.3f  max ratio %6.1f  value nets %s  results %s  own estimate %+.2f" % (w, eta, kl.mean(), ratio.max(), out[0], out[1], own))
