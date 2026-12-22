"""Which deck file did each play-training iteration use? Check that the cards named by actions are in the two decks."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
import struct, zstandard
G = DN / "runs/bridge-play/games"
def parse(f):
    buf = zstandard.ZstdDecompressor().stream_reader(open(f, "rb")).read(); i = 0; out = []
    while i < len(buf):
        deal, n = struct.unpack_from("<QB", buf, i); i += 9; pol = tuple(buf[i:i + n]); i += n; tag, na = struct.unpack_from("<QI", buf, i); i += 12
        act = np.frombuffer(buf, "<u2", na, i); i += 2 * na; sc = struct.unpack_from("<%df" % n, buf, i); i += 4 * n
        out.append((deal, pol, tag, act, sc))
    return out
if __name__ == "__main__":
    banks = {"decks0": decks_matrix(DN / "bridge/decks0.jsonl"), "c00": None, "current": np.load(W / "current-decks.npy")}
    rows = []
    for d in sorted((DN / "bridge/gen/c00").glob("b*/decks.jsonl")): rows.append(decks_matrix(d))
    banks["c00"] = np.concatenate(rows); print({k: v.shape for k, v in banks.items()})
    # by vocabulary id
    BV = {}
    for k, M in banks.items():
        V = np.zeros((len(M), 288), bool); V[:, COL2VOC] = M > 0; BV[k] = V
    for it in (0, 5, 50, 200, 300, 340, 380, 405, 411, 412, 420, 600, 900, 905, 1000, 1500, 1960):
        f = G / f"i{it:05d}.bin.zst"
        if not f.exists(): print(it, "missing"); continue
        g = parse(f)[:300]; res = {}
        for k, V in BV.items():
            n = len(V); ok = tot = 0
            for deal, pol, tag, act, sc in g:
                a, b = pair_of(np.array([deal], np.uint64), n); c = np.unique((act[act >= 64] - 64) // 8); c = c[(c > 0) & (c < 288)]
                ok += (V[a[0]] | V[b[0]])[c].sum(); tot += len(c)
            res[k] = round(ok / max(tot, 1), 3)
        pols = {}
        for x in g: pols[x[1]] = pols.get(x[1], 0) + 1
        print(it, res, "policies", dict(sorted(pols.items(), key=lambda t: -t[1])[:4]), "actions/game %.0f" % np.mean([len(x[3]) for x in g]), "score", g[0][4])
