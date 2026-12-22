"""Deck file for the three-arm test: rows 0-1151 the final drafter's decks as built, 1152-2303 the same decks with the weakest spell
swapped for one more basic, 2304-3455 the cycle-0 drafter's decks. Also writes what every scorer predicts, before any game."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf, fit_bt as fit2
from scorer_free import weights_of
from ceil import sig
import collections, warnings; warnings.filterwarnings("ignore")
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); nb = len(nm) - 5; land = np.array([bool(CARDS[c]["land"]) for c in nm]); col = {c: i for i, c in enumerate(nm)}; DP = D / "deep"
g = np.load(D / "ppo-games.npz"); M = np.load(D / "decks0.npy").astype(int); k = np.flatnonzero((g["pa"] == 0) & (g["pb"] == 0) & (g["s0"] != 0)); a, b, y = g["a"][k], g["b"][k], (g["s0"][k] > 0).astype(int); nl = M[:, land].sum(1)
bins = lambda v: np.eye(5, dtype=np.float32)[np.clip(v, 15, 19) - 15]; f5 = lambda m: np.concatenate([bf(m, nm).astype(np.float32)[:, :-4], bins(m[:, land].sum(1))], 1)
rng = np.random.default_rng(0); hot = (nl[a] >= 18) | (nl[b] >= 18); s_ = np.r_[np.flatnonzero(hot), rng.choice(np.flatnonzero(~hot), 350000, replace=False)]
w5, _, H = fit2(f5(M), np.column_stack([a[s_], b[s_], 2 * y[s_]]), C=.1, iters=6); w5 = w5.astype(np.float32)
lines = (DP / "mix.jsonl").read_text().splitlines(); assert len(lines) == 2304
Md = np.zeros((2304, len(nm)), int)
for r, l in enumerate(lines):
    for x in json.loads(l)["deck"]: Md[r, col[x]] += 1
O = Md[:1152]; n0 = O[:, land].sum(1); X0 = f5(O) @ w5; best = np.full(1152, -9.); cut = np.zeros(1152, int); bas = O[:, nb:].argmax(1) + nb
for j in np.flatnonzero(~land):
    h = np.flatnonzero(O[:, j] > 0)
    if len(h) == 0: continue
    m2 = O[h].copy(); m2[:, j] -= 1; m2[np.arange(len(h)), bas[h]] += 1; d = f5(m2) @ w5 - X0[h]; u = d > best[h]; best[h[u]] = d[u]; cut[h[u]] = j
V = O.copy(); V[np.arange(1152), cut] -= 1; V[np.arange(1152), bas] += 1; assert (V.sum(1) == O.sum(1)).all() and (V >= 0).all() and (V[:, land].sum(1) == n0 + 1).all()
var = [json.dumps({"deck": [nm[j] for j in np.repeat(np.arange(len(nm)), v)]}) for v in V]; (DP / "arms.jsonl").write_text("\n".join(lines[:1152] + var + lines[1152:]) + "\n")
np.savez(DP / "arms.npz", M=np.concatenate([O, V, Md[1152:]]).astype(np.uint8), cut=cut, lands=n0); print("rows", 1152 + len(var) + 1152, "lands before", dict(collections.Counter(n0.tolist())), "| cut most:", collections.Counter(nm[j] for j in cut).most_common(6))
A = np.concatenate([O, V, Md[1152:]]); X = bf(A, nm).astype(np.float32); B = REPO / "mtg/data.nosync/bridge"; arm = np.arange(3456) // 1152
S = {"free, five land bins": f5(A) @ w5, "free": X @ np.load(D / "s_ppo.npz")["w"].astype(np.float32), "pooled": X @ np.load(D / "s_pooled.npz")["w"].astype(np.float32), "last refit": X @ weights_of(json.loads((B / "s-current.json").read_text()), nm).astype(np.float32), "s0": X @ weights_of(json.loads((B / "s0.json").read_text()), nm).astype(np.float32)}
wr = lambda x, z: sig(x[:, None] - z[None, ::4]).mean()
print("predictions (win rate of the first against the second)")
for t, s in S.items():
    o, v, c = s[arm == 0], s[arm == 1], s[arm == 2]; p = lambda m: wr(v[m], o)-wr(o[m], o)
    print(f"  {t:22s} one more land: all {100*p(n0>0):+.2f} points, 16 lands -> 17 {100*p(n0==16):+.2f}, 17 -> 18 {100*p(n0==17):+.2f} | final as built vs cycle 0: {wr(o, c):.3f} (its 17-land decks {wr(o[n0==17], c):.3f}, 16-land {wr(o[n0==16], c):.3f}) | with one more land vs cycle 0: {wr(v, c):.3f}")
