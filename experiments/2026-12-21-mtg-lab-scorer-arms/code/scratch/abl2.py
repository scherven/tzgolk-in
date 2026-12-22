"""The card-swap pilot as a deep set: 200 decks x 4 opponents x 10 deals x 6 near-copies. True spread from results against DIFFERENT opponents."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
from ceil import sig, sigma_of, ceiling
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
import warnings; warnings.filterwarnings("ignore")
z = np.load(D / "labels.npz"); who, batch, src = z["who"], z["batch"], z["src"]; nm = [str(x) for x in z["names"]]
# where does arm A sit in a batch?  A = {0: D, 1: D@1, 2: H, 3: P}[batch % 4]
pat = None
for s_ in (1, 2):
    for t in np.unique(batch[src == s_]):
        w = who[(src == s_) & (batch == t)]; u, c = np.unique(w, return_counts=True); a_ = u[c.argmin()]; m = w == a_
        if m.sum() == 400: pat = m if pat is None else pat; print("src", s_, "batch", t, "minority", a_, "same seats as the first batch:", (m == pat).all())
A = {0: "D", 1: "D1", 2: "H", 3: "P"}; Bm = {0: "P1", 1: "D", 2: "D", 3: "D1"}
Mc = np.load(D / "current-decks.npy"); N = len(Mc); i = np.arange(N); b4 = (i // 3200) % 4; typ = np.where(pat[i % 3200], np.array([A[k] for k in range(4)])[b4], np.array([Bm[k] for k in range(4)])[b4]); print("types in the file", {k: int((typ == k).sum()) for k in np.unique(typ)})
# sanity check of the types: mean score by type
Xc = bf(Mc, z["names"]).astype(np.float32); B = REPO / "mtg/data.nosync/bridge"
S = {k: (Xc @ weights_of(json.loads((B / f).read_text()), nm).astype(np.float32)).astype(float) for k, f in (("s0", "s0.json"), ("last refit", "s-current.json"))}
S["free"] = (Xc @ np.load(D / "s_ppo.npz")["w"].astype(np.float32)).astype(float); S["pooled"] = (Xc @ np.load(D / "s_pooled.npz")["w"].astype(np.float32)).astype(float)
print("mean pooled score by type (logits)", {k: round(float(S["pooled"][typ == k].mean()), 2) for k in np.unique(typ)}, "sd", {k: round(float(S["pooled"][typ == k].std()), 2) for k in np.unique(typ)})
rows = [json.loads(l) for l in open(B / "phase0/ablate/games.jsonl")]; R = np.full((200, 4, 6, 10), np.nan); sx = np.zeros(200, int); so = np.zeros((200, 4), int); vi = {}
for r in rows:
    k = 0 if r["card"] is None else vi.setdefault((r["deck"], r["card"]), 1 + sum(1 for q in vi if q[0] == r["deck"])); g = {}
    for d_, _, w_ in r["games"]: g[d_] = w_
    R[r["deck"], r["oi"], k] = list(g.values()); sx[r["deck"]] = r["src"]; so[r["deck"], r["oi"]] = r["opp"]
print("filled", np.isfinite(R).mean(), "| types of the 200 decks", {k: int((typ[sx] == k).sum()) for k in np.unique(typ[sx])})
m = R.mean((2, 3)) - R.mean()                      # deck x opponent mean over deals and near-copies
rng = np.random.default_rng(0)
def U(r):                                              # mean product over pairs of different opponents
    t = r.sum(1); return (t * t - (r * r).sum(1)) / 12
for tag, sel in (("final drafter (best move or sampled)", np.isin(typ[sx], ["D", "D1"])), ("all 200", np.ones(200, bool))):
    k = np.flatnonzero(sel)
    # take the opponent's strength out with S (free of noise in these games), and centre
    for adj in ("no opponent adjustment", "opponent's S subtracted"):
        r = R[k].mean((2, 3)); r = r - r.mean()
        if adj[0] == "o": so_ = S["pooled"][so[k]]; sx_ = S["pooled"][sx[k]][:, None]; r = R[k].mean((2, 3)) - (sig(sx_ - so_) - sig(sx_ - S["pooled"][typ == "D"].mean())); r = r - r.mean()
        v = U(r); bs = [U(r[j] - r[j].mean()).mean() for j in (rng.integers(0, len(k), len(k)) for _ in range(2000))]
        print(f"{tag}, {adj}: n {len(k)} decks  V {v.mean():.5f} [{np.percentile(bs,2.5):.5f},{np.percentile(bs,97.5):.5f}]  sd {100*max(v.mean(),0)**.5:.1f} points")
    rb = r.mean(1); V = v.mean(); line = "   correlation with true strength:"
    for n_, s in S.items():
        x = s[sx[k]]; f = lambda j: np.cov(x[j], rb[j])[0, 1] / (x[j].std(ddof=1) * max(U(r[j] - r[j].mean()).mean(), 1e-6) ** .5); q = [f(rng.integers(0, len(k), len(k))) for _ in range(2000)]; line += f" {n_} {f(np.arange(len(k))):.2f} [{np.percentile(q,2.5):.2f},{np.percentile(q,97.5):.2f}] (slope {np.cov(x, rb)[0,1]/x.var(ddof=1):.3f}, sd {23.4*x.std():.1f});"
    print(line)
print("\n==== corrected: seats cannot be identified, batches can. batch % 4 == 1 holds only the final drafter's decks (7 best move + 1 sampled per pod)")
bs4 = (np.arange(N) // 3200) % 4
print("mean pooled score by batch kind (logits)", {int(k): round(float(S["pooled"][bs4 == k].mean()), 2) for k in range(4)}, "sd", {int(k): round(float(S["pooled"][bs4 == k].std()), 2) for k in range(4)})
for tag, sel in (("pure final-drafter batches", bs4[sx] == 1), ("batches 1-3 (92% final drafter, 4% heuristic, 4% pretrained)", bs4[sx] > 0), ("batch kind 0 (7/8 pretrained, sampled)", bs4[sx] == 0)):
    k = np.flatnonzero(sel); so_ = S["pooled"][so[k]]; sx_ = S["pooled"][sx[k]][:, None]; r = R[k].mean((2, 3)) - (sig(sx_ - so_) - sig(sx_ - S["pooled"][bs4 == 1].mean())); r = r - r.mean()
    bs = [U(r[j] - r[j].mean()).mean() for j in (rng.integers(0, len(k), len(k)) for _ in range(2000))]; print(f"{tag}: n {len(k)}  V {U(r).mean():.5f} [{np.percentile(bs,2.5):.5f},{np.percentile(bs,97.5):.5f}]  sd {100*max(U(r).mean(),0)**.5:.1f} [{100*max(np.percentile(bs,2.5),0)**.5:.1f},{100*np.percentile(bs,97.5)**.5:.1f}] points")
    rb = r.mean(1); line = "   "
    for n_, s in S.items(): x = s[sx[k]]; line += f" {n_}: r {np.cov(x, rb)[0,1]/(x.std(ddof=1)*max(U(r).mean(),1e-6)**.5):.2f}, slope {np.cov(x, rb)[0,1]/x.var(ddof=1):.3f};"
    print(line)
