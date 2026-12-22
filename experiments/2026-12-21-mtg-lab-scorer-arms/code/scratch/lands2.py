"""Randomised check: the card-swap pilot replaced random spells by a basic land, same deals and shuffles, final play net on both sides.
Value of a card over a land, by the deck's number of lands and by the card's weight in the scorer."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_free import weights_of
import collections, warnings; warnings.filterwarnings("ignore")
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); land = np.array([bool(CARDS[c]["land"]) for c in nm]); col = {c: i for i, c in enumerate(nm)}
B = REPO / "mtg/data.nosync/bridge"; Mc = np.load(D / "current-decks.npy"); rows = [json.loads(l) for l in open(B / "phase0/ablate/games.jsonl")]
one = lambda r: {g[0]: g[2] for g in r["games"]}; base = {(r["deck"], r["oi"]): one(r) for r in rows if r["card"] is None}; dif = collections.defaultdict(list); src = {}
for r in rows:
    src[r["deck"]] = r["src"]
    if r["card"] is None: continue
    b = base[(r["deck"], r["oi"])]; dif[(r["deck"], r["card"])] += [v - b[k] for k, v in one(r).items()]      # land instead of the card
key = list(dif); v = np.array([np.mean(dif[k]) for k in key]); dk = np.array([k[0] for k in key]); nl = np.array([Mc[src[k[0]]][land].sum() for k in key]); is_land = np.array([bool(CARDS[k[1]]["land"]) for k in key])
W_ = {"free": np.load(D / "s_ppo.npz")["w"], "pooled": np.load(D / "s_pooled.npz")["w"], "last refit": weights_of(json.loads((B / "s-current.json").read_text()), nm), "s0": weights_of(json.loads((B / "s0.json").read_text()), nm)}
bas = np.array([w_ for w_ in [0]]); print("swaps", len(v), "of which nonbasic lands", is_land.sum(), "| lands in the decks", dict(collections.Counter(nl.tolist())))
def est(m, tag):
    d = dk[m]; x = v[m]; u, inv = np.unique(d, return_inverse=True); s = np.bincount(inv, x - x.mean()); se = (s ** 2).sum() ** .5 / m.sum(); print(f"  {tag:58s} n {m.sum():4d}  land instead of the card: {100*x.mean():+.2f} +-{196*se:.2f} points"); return x.mean(), se
ns = ~is_land; est(ns, "all spells, random"); est(ns & (nl == 16), "decks with 16 lands -> 17"); est(ns & (nl == 17), "decks with 17 lands -> 18")
for n_, w in W_.items():
    wc = np.array([w[col[k[1]]] for k in key]); print(f"by weight of the card in '{n_}'")
    q = np.quantile(wc[ns], [.2, .4, .6, .8]); g = np.digitize(wc, q)
    for t in range(5): est(ns & (g == t), f"fifth {t+1} (mean weight {wc[ns&(g==t)].mean():+.3f})")
    x, y = wc[ns] - wc[ns].mean(), v[ns]; bs = []; rng = np.random.default_rng(0); u = np.unique(dk[ns]); idx = [np.flatnonzero(dk[ns] == t) for t in u]
    for _ in range(1000):
        j = np.concatenate([idx[t] for t in rng.integers(0, len(u), len(u))]); bs.append(np.polyfit(x[j], y[j], 1)[0])
    print(f"  slope on the weight {np.polyfit(x, y, 1)[0]:+.3f} [{np.percentile(bs,2.5):+.3f},{np.percentile(bs,97.5):+.3f}] win probability per logit (expected about -0.234)")
# the lowest-weight card among the five swapped in each deck
for n_ in ("free", "pooled"):
    wc = np.array([W_[n_][col[k[1]]] for k in key]); low = np.zeros(len(v), bool)
    for t in np.unique(dk):
        h = np.flatnonzero((dk == t) & ns); low[h[wc[h].argmin()]] = True
    est(low, f"lowest of the deck's five by '{n_}'"); est(low & (nl == 17), "   of these, decks with 17 lands -> 18"); est(low & (nl == 16), "   of these, decks with 16 lands -> 17")
