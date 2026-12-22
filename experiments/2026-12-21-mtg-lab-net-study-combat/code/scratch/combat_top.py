"""Fight test re-scored: against 'c08 merely less random' at the same KL, and for the player that takes its top move."""
import sys, re
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np, torch
import net_study_combat as C, net_study_adv as V
kind, kls = sys.argv[1], [float(x) for x in sys.argv[2].split(",")]
m = C.Moves(kind, [n for n, _ in C.chunks()][18:], torch.device("cpu"))
t = V.Test.__new__(V.Test)
t.lp, t.act, t.nlegal, t.game = m.lp, m.act, m.count, m.game
t.cnt, t.off, t.mine = m.count, m.off, m.off + m.act
t.a, t.yv = (m.v2 - m.v).astype(np.float64), (m.y - m.v).astype(np.float64)
_, t.gi = np.unique(m.game, return_inverse=True); t.G = m.n_games
t.top0 = t.top(t.lp)
W = np.random.default_rng(3).multinomial(t.G, np.full(t.G, 1 / t.G), size=2000).astype(np.float64) / t.G
print(kind, len(t.a), "decisions in", t.G, "games; points of win rate per player and game")
for kl in kls:
    print("mean KL over these decisions", kl)
    base = None
    for w in ["sharper"] + sys.argv[3:]:
        qs = [t.lp] if w == "sharper" else [np.load(f)["q"] for f in sorted((C.DIR / "q").glob(f"{kind}{w}-s[0-9].npz")) if "q" in np.load(f).files]
        if not qs: print("  ", w, "no scores saved"); continue
        g = [t.gains(t.q(q), kl) for q in qs]
        out = f"  {w:18s} x{len(qs)}"
        for k in ("v", "y", "top_v", "top_y"):
            x = np.mean([t.per_game(h[k]) for h in g], 0); b = W @ x
            out += f" | {k} {x.mean():+.2f} [{np.percentile(b, 2.5):+.2f}, {np.percentile(b, 97.5):+.2f}]"
        print(out, "| top moves changed %.1f%%" % (100 * np.mean([h["moved"].mean() for h in g])))
