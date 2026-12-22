"""The play net's value head on the very decks it trained on (decks0): how much of their true strength does it know?"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
from v1 import deck_values, obs_templates
spec = json.loads((LAB / "sp-c08/spec.json").read_text()); m = load_net(DN / "runs/bridge-play/nets/i01960.safetensors", spec); obs0, mobs = obs_templates()
M = np.load(W / "decks0.npy"); n = 10000; V0, H = deck_values(m, M[:n], 16, 0, obs0, mobs); np.savez(W / "decks0-values.npz", V0=V0, H=H)
g = np.load(W / "ppo-games.npz"); k = (g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0); a, b, y = g["a"][k], g["b"][k], (g["s0"][k] > 0) - .5
i = np.r_[a, b]; r = np.r_[y, -y].astype(float); N = len(M); nn = np.bincount(i, minlength=N); mean = np.bincount(i, r, minlength=N) / nn; noise = .25 / nn
from scorer_models import base_features
s = base_features(M, np.array(NAMES)) @ np.load(W / "s_ppo.npz")["w"].astype(np.float32)
V = mean.var() - noise.mean(); print("true variance of strength %.5f (sd %.4f), games per deck %.0f" % (V, V ** .5, nn.mean()))
def r_true(x, idx): return np.cov(x[idx], mean[idx])[0, 1] / (x[idx].std() * V ** .5)
idx = np.arange(n); rng = np.random.default_rng(0)
for nme, x in (("value, no hand", V0), ("value, 16 random hands", H.mean(1)), ("value, 8 hands on the play", H[:, 0::2].mean(1)), ("additive scorer (free labels)", s[:n])):
    bs = [r_true(x, rng.integers(0, n, n)) for _ in range(300)]; print(f"{nme:32s} r with true strength {r_true(x, idx):.3f} [{np.percentile(bs, 2.5):.3f},{np.percentile(bs, 97.5):.3f}]")
A = np.column_stack([np.ones(n), s[:n], H.mean(1)]); w = np.linalg.lstsq(A, mean[:n], rcond=None)[0]; p = A @ w; print("both: r %.3f, weights %s" % (np.cov(p, mean[:n])[0, 1] / (p.std() * V ** .5), np.round(w, 3)))
