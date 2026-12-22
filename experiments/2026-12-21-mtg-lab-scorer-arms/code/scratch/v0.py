"""First-decision values of the self-play chunks, and V0(deck) for the deck bank."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
import time
SP = LAB / (sys.argv[1] if len(sys.argv) > 1 else "sp-c08")
net = sys.argv[2] if len(sys.argv) > 2 else str(DN / "runs/bridge-play/nets/i01960.safetensors")
bank = DN / "runs/bridge/decks/current.jsonl"
spec = json.loads((LAB / "sp-c08/spec.json").read_text())
m = load_net(net, spec)
fM = W / "current-decks.npy"
if not fM.exists():
    np.save(fM, decks_matrix(bank))
M = np.load(fM); n = len(M)
t0 = time.time(); out = []
obs0 = None
for c in sorted(SP.glob("c*/done")):
    b = load_iteration(c.parent, spec); off = np.concatenate([[0], np.cumsum(b["nsp"])]); g, mv = b["game"], b["mover"]
    logs = [x for f in read_logs(c.parent) for x in f]
    assert len(logs) == b["n_games"]
    deal = np.array([x[0] for x in logs], np.uint64); score = np.array([x[2] for x in logs])
    a_, b_ = pair_of(deal, n)
    # first record of the game (the d20 winner choosing who starts), and each seat's first mulligan decision
    _, first = np.unique(g, return_index=True)
    ok = (b["obs"][first, 0] == 0) & (b["kind"][first] == 0)
    key = g * 2 + mv; mu = np.flatnonzero(b["kind"] == 3); _, fi = np.unique(key[mu], return_index=True); mull = mu[fi]
    if obs0 is None:
        o = b["obs"][first]; print("chooser obs identical:", (o == o[0]).all(1).mean(), "varying cols", np.flatnonzero((o != o[0]).any(0)), o[0][np.flatnonzero((o != o[0]).any(0))])
        obs0 = o[0].copy(); np.save(W / "obs0.npy", obs0)
        # do the deal-derived decks match the records? seat of the first mover holds its deck in slot 11
        bad = 0
        for i in range(200):
            r = first[i]; ids = b["sp"][off[r]:off[r + 1]]; d = a_[i] if mv[r] == 0 else b_[i]
            want = np.sort(np.repeat(COL2VOC, M[d])) ; got = np.sort(ids[ids % SLOTS == 11] // SLOTS); bad += not np.array_equal(want, got)
        print("decks recovered from the deal: mismatches in 200 games:", bad)
    rows = np.concatenate([first, mull])
    ids = np.concatenate([b["sp"][off[r]:off[r + 1]] for r in rows]); cnt = b["nsp"][rows]
    v = value(m, b["obs"][rows], ids, cnt)
    v0 = np.full(len(logs), np.nan); v0[g[first]] = v[:len(first)]
    vm = np.full((len(logs), 2), np.nan); vm[g[mull], mv[mull]] = v[len(first):]
    active = np.full(len(logs), -1); act_m = mull[b["obs"][mull, 1] == 1]; active[g[act_m]] = mv[act_m]
    out.append(np.column_stack([a_, b_, score[:, 0], mv[first], v0, vm, active]))
    print(c.parent.name, "%.0fs" % (time.time() - t0), flush=True)
R = np.concatenate(out); np.save(W / f"{SP.name}-first.npy", R)
print(R.shape)
