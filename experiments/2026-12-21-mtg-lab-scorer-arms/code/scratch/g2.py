"""All play-training games -> a, b (rows of decks0.jsonl), iteration, policies, result, number of actions."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
import struct, zstandard, time
G = DN / "runs/bridge-play/games"; t0 = time.time()
dec = zstandard.ZstdDecompressor(); rows = []
files = sorted(G.glob("i*.bin.zst"))
for f in files:
    it = int(f.name[1:6]); buf = dec.stream_reader(open(f, "rb")).read(); i = 0
    while i < len(buf):
        deal, n = struct.unpack_from("<QB", buf, i); p = buf[i + 9:i + 9 + n]; i += 9 + n; na = struct.unpack_from("<I", buf, i + 8)[0]; i += 12 + 2 * na
        s0, s1 = struct.unpack_from("<2f", buf, i); i += 8
        rows.append((deal, it, p[0], p[1], s0, s1, na))
print(len(files), "files", len(rows), "games %.0fs" % (time.time() - t0))
deal = np.array([r[0] for r in rows], np.uint64); R = np.array([r[1:] for r in rows], np.float32)
a, b = pair_of(deal, 30000)
np.savez(W / "ppo-games.npz", a=a.astype(np.int32), b=b.astype(np.int32), it=R[:, 0].astype(np.int32), pa=R[:, 1].astype(np.int8), pb=R[:, 2].astype(np.int8), s0=R[:, 3], s1=R[:, 4], na=R[:, 5].astype(np.int32), deal=deal)
M = decks_matrix(DN / "bridge/decks0.jsonl"); np.save(W / "decks0.npy", M)
print("scores", np.unique(R[:, 3], return_counts=True), "distinct deals", len(np.unique(deal)))
# where do these decks come from?
z = np.load(W / "labels.npz"); key = {}
L = z["deck"][z["src"] == 0]; who = z["who"][z["src"] == 0]; bat = z["batch"][z["src"] == 0]
H = {r.tobytes(): i for i, r in enumerate(L)}
hit = np.array([H.get(r.tobytes(), -1) for r in M]); print("decks0 found in gen-a:", (hit >= 0).mean(), "types", np.bincount(who[hit[hit >= 0]], minlength=5), "batches", np.unique(bat[hit[hit >= 0]])[:80])
np.save(W / "decks0-in-gena.npy", hit)
