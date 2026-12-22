"""Adds arm D to the three-arm deck file: the same 1,152 pools as arm A, built by the pooled free-label scorer instead of the last refit (same limits).
Writes arms4.jsonl / arms4.npz and every scorer's prediction for every arm, before any game."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from lib import *
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_models import base_features as bf
from scorer_free import weights_of
from greedy_build import Builder
from scorer_gen import full
from ceil import sig
from multiprocessing import Pool
import collections, warnings; warnings.filterwarnings("ignore")
nm = sorted(c for c in CARDS if c not in BASICS) + list(BASICS); land = np.array([bool(CARDS[c]["land"]) for c in nm]); cre = np.array([bool(CARDS[c]["creature"]) for c in nm]) & ~land; col = {c: i for i, c in enumerate(nm)}; DP = D / "deep"; B_ = REPO / "mtg/data.nosync/bridge"
R = [json.loads(l) for l in open(DP / "pools.jsonl")]; PATHS = {"last refit": B_ / "s-current.json", "pooled": D / "s-pooled.json"}
def job(q):
    k, p = q; return full(BL[k].build([c["card"] if isinstance(c, dict) else c for c in p])[1], CARDS)
BL = {k: Builder(p) for k, p in PATHS.items()}
if __name__ == "__main__":
    lines = (DP / "arms.jsonl").read_text().splitlines(); z = np.load(DP / "arms.npz"); assert len(lines) == 3456 and len(z["M"]) == 3456
    with Pool(2) as pool:
        chk = pool.map(job, [("last refit", q["picks"]) for q in R[:120]], 10); print("the Python builder repeats the stored deck:", sum(sorted(x) == sorted(q["deck"]) for x, q in zip(chk, R)), "of 120", flush=True)
        new = pool.map(job, [("pooled", q["picks"]) for q in R], 16)
    assert all(len(x) == 40 for x in new); Md = np.zeros((1152, len(nm)), int)
    for r, d in enumerate(new):
        for x in d: Md[r, col[x]] += 1
    M = np.concatenate([z["M"], Md.astype(np.uint8)]); (DP / "arms4.jsonl").write_text("\n".join(lines + [json.dumps({"deck": x}) for x in new]) + "\n"); np.savez(DP / "arms4.npz", M=M, cut=z["cut"], lands=z["lands"])
    A = M[:1152].astype(int); nb = len(nm) - 5; ch = np.abs(A[:, :nb] - Md[:, :nb]).sum(1) / 2; n0, n1 = A[:, land].sum(1), Md[:, land].sum(1)
    print("cards changed per deck: mean %.1f, none in %.0f%% | lands %s -> %s | creatures %.1f -> %.1f" % (ch.mean(), 100 * (ch == 0).mean(), dict(collections.Counter(n0.tolist())), dict(collections.Counter(n1.tolist())), A[:, cre].sum(1).mean(), Md[:, cre].sum(1).mean()))
    df = (Md[:, :nb].astype(int) - A[:, :nb]).sum(0); o = np.argsort(df); print("built in more:", [(nm[i], int(df[i])) for i in o[::-1][:10]], "\nbuilt in less:", [(nm[i], int(df[i])) for i in o[:10]])
    X = bf(M.astype(int), nm).astype(np.float32); arm = np.arange(4608) // 1152; S = {"pooled": weights_of(json.loads((D / "s-pooled.json").read_text()), nm), "free": np.load(D / "s_ppo.npz")["w"], "last refit": weights_of(json.loads((B_ / "s-current.json").read_text()), nm), "s-c01": weights_of(json.loads((B_ / "s-c01.json").read_text()), nm), "s0": weights_of(json.loads((B_ / "s0.json").read_text()), nm)}
    wr = lambda x, q: sig(x[:, None] - q[None, ::4]).mean()
    print("predicted win rates | A vs C | B vs A | D vs A | D vs C")
    for t, w in S.items():
        s = X @ w.astype(np.float32); a, b, c, d = (s[arm == k] for k in range(4)); print(f"  {t:12s} {wr(a, c):.3f}  {.5+wr(b, a)-wr(a, a):.3f}  {.5+wr(d, a)-wr(a, a):.3f}  {wr(d, c):.3f}")
