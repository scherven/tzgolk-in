"""How much does one card-swap game teach an additive scorer, against one ordinary game between two decks?
Measured where possible: the pilot's own paired errors; ordinary games: the refit formula checked in h6b.py."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
import collections, math
P = REPO / "mtg/data.nosync/bridge/phase0/ablate"; rows = [json.loads(l) for l in open(P / "games.jsonl")]
base = {(r["deck"], r["oi"]): {g[0]: g[2] for g in r["games"]} for r in rows if r["card"] is None}
diff = collections.defaultdict(list); nb = sum(len({g[0] for g in r["games"]}) for r in rows if r["card"] is None); nv = 0
for r in rows:
    if r["card"] is None: continue
    b = base[(r["deck"], r["oi"])]; v = {g[0]: g[2] for g in r["games"]}; nv += len(v); diff[(r["deck"], r["card"])] += [b[k] - v[k] for k in v if k in b]
d = np.array([np.mean(v) for v in diff.values()]); n = np.array([len(v) for v in diff.values()]); se2 = np.array([np.var(v, ddof=1) / len(v) for v in diff.values()])
print("values", len(d), "distinct deals per value", n.mean(), "distinct games: base", nb, "variants", nv, "-> per value %.0f" % ((nb + nv) / len(d)))
print("mean paired se of a value %.4f win probability = %.3f logits of card weight" % (np.sqrt(se2).mean(), np.sqrt(se2.mean()) / .234))
gpv = (nb + nv) / len(d); info = 1 / (se2.mean() / .234 ** 2 * gpv); print("information about one card's weight per distinct game: %.3f" % info)
# deck-level error if N games are spent on swaps, cards sampled as the final drafter plays them; against 75/N (all decks) for ordinary games
R = [json.loads(l) for l in open(D / "deep/pools.jsonl")]; C = collections.Counter(); M = np.zeros((len(R), 400)); ix = {}
for r, q in enumerate(R):
    for c in q["deck"]:
        if c in BASICS: continue
        M[r, ix.setdefault(c, len(ix))] += 1
M = M[:, :len(ix)]; f = M.mean(0); per_deck = f.sum(); k = f > .02
v = M.var(0)[k]; share = f[k] / per_deck; e = (v / (info * share)).sum() * .234 ** 2
print("error variance of a deck's predicted win probability: %.0f / N for card swaps (cards in more than 2%% of decks), 75 / N for ordinary games -> swaps need %.0f times the games" % (e, e / 75))
# the same with the best case for swaps: only half the noise again
print("spread of true swap values: observed var %.5f, noise %.5f, signal %.5f+-%.5f" % (d.var(ddof=1), se2.mean(), d.var(ddof=1) - se2.mean(), 1.96 * d.var(ddof=1) * (2 / len(d)) ** .5))
