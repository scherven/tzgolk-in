"""Which cards does the final drafter lean on, and did the thin refits overrate them?"""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); nm = [str(x) for x in z["names"]]; nb = [c for c in nm if c not in BASICS]; k0 = len(nb); who, src = z["who"], z["src"]
Mc = np.load(D / "current-decks.npy"); Xc = bf(Mc, nm); rng = np.random.default_rng(0)
B = REPO / "mtg/data.nosync/bridge"; w = {k: weights_of(json.loads((B / f).read_text()), nm) for k, f in (("s0", "s0.json"), ("cur", "s-current.json"))}; wf = np.load(D / "s_ppo.npz")["w"]
a, b = [], []
for t in range(16):
    if t % 4 != 3: a.append(rng.integers(0, 3200, 8000) + 3200 * t); b.append(rng.integers(0, 3200, 8000) + 3200 * t)
a, b = np.concatenate(a), np.concatenate(b); x = Xc[a] - Xc[b]; p = sig(x @ w["cur"].astype(np.float32)); H = ((x * (p * (1 - p))[:, None]).T @ x).astype(float) * 77e3 / len(a)
J = np.linalg.inv(2 * H + np.eye(H.shape[0]) * 10); S = J @ (4 * H) @ J; se = np.sqrt(np.diag(S))
R = [json.loads(l) for l in open(D / "deep/pools.jsonl")]; col = {c: i for i, c in enumerate(nm)}; Md = np.zeros((len(R), len(nm)), np.float32)
for r, q in enumerate(R):
    for c in q["deck"]: Md[r, col[c]] += 1
fd = Md[:, :k0].mean(0); fc = {"P1 c00": z["deck"][(src == 1) & (who == 2)][:, :k0].mean(0), "D c01": z["deck"][(src == 2) & (who == 3)][:, :k0].mean(0)}
cw = lambda v: v[:k0] - np.average(v[:k0], weights=fd + 1e-3)      # weights relative to the average card in its decks
cc, cf, c0 = cw(w["cur"]), cw(wf), cw(w["s0"])
adopt = fd - fc["D c01"]                                            # copies per deck: final drafter minus the cycle-0 drafter
print("copies per deck gained by the final drafter over the cycle-0 one, against the change of weight (s-current minus free labels, logits)")
print("   correlation over cards: %.2f;   with s-current itself: %.2f;   with the free-label weight: %.2f" % tuple(np.corrcoef(adopt, v)[0, 1] for v in (cc - cf, cc, cf)))
print("   decks' predicted gain from this shift (final minus cycle-0 decks): s-current %+.4f, free labels %+.4f, s0 %+.4f (win probability)" % tuple(.234 * (adopt @ v) for v in (cc, cf, c0)))
o = np.argsort(-adopt); print("most adopted cards:            copies final / cycle-0 / pretrained   weight: s-current (se)  free labels  s0")
for j in list(o[:12]) + list(o[-8:]): print(f"   {nb[j]:32s} {fd[j]:.2f} / {fc['D c01'][j]:.2f} / {fc['P1 c00'][j]:.2f}      {cc[j]:+.2f} ({se[j]:.2f})   {cf[j]:+.2f}   {c0[j]:+.2f}")
