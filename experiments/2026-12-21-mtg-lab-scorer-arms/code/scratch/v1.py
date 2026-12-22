"""V0(deck) = value head at 'choose who starts' with only the library known; Vm(deck) = mean over random
opening hands at the first mulligan decision. Compared with the additive scorers on the self-play games."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
import time
from scorer_models import base_features, gain, auc
spec = json.loads((LAB / "sp-c08/spec.json").read_text())


def deck_values(m, M, hands=16, seed=0, obs0=None, mobs=None):
    ids, cnt = lib_ids(M)
    o = np.repeat(obs0[None], len(M), 0)
    v = []
    for act in (0, 1):
        o[:, 1] = act; v.append(value(m, o, ids, cnt))
    V0 = (v[0] + v[1]) / 2
    # random opening hands: 7 cards to slot 0, the rest stay in slot 11
    rng = np.random.default_rng(seed); cards = ids.reshape(len(M), 40)  # every deck has 40 cards
    acc = np.zeros((len(M), hands), np.float32)
    for h in range(hands):
        k = np.argsort(rng.random(cards.shape), 1)[:, :7]; c = cards.copy(); np.put_along_axis(c, k, np.take_along_axis(c, k, 1) - 11, 1)
        o = np.repeat(mobs[h % 2][None], len(M), 0); acc[:, h] = value(m, o, c.reshape(-1), np.full(len(M), 40))
    return V0, acc


def obs_templates():
    """The dense observation at 'choose who starts' and at the first mulligan decision (on the play / draw)."""
    b = load_iteration(LAB / "sp-c08/c000", spec); g = b["game"]
    _, first = np.unique(g, return_index=True); obs0 = b["obs"][first[0]].copy()
    mu = np.flatnonzero((b["kind"] == 3)); key = g[mu] * 2 + b["mover"][mu]; _, fi = np.unique(key, return_index=True); mu = mu[fi]
    out = []
    for act in (1, 0):
        o = b["obs"][mu[b["obs"][mu, 1] == act]]; u, c = np.unique(o, axis=0, return_counts=True); out.append(u[c.argmax()].copy()); print("mulligan obs, active", act, "most common share", c.max() / len(o))
    return obs0, out


if __name__ == "__main__":
    m = load_net(DN / "runs/bridge-play/nets/i01960.safetensors", spec)
    obs0, mobs = obs_templates()
    M = np.load(W / "current-decks.npy"); print("deck sizes", np.unique(M.sum(1), return_counts=True))
    t = time.time(); V0, H = deck_values(m, M, 16, 0, obs0, mobs); print("values for", len(M), "decks: %.0fs" % (time.time() - t))
    np.savez(W / "current-values.npz", V0=V0, H=H)
