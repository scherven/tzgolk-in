"""Value head at every decision of every self-play game of a folder. usage: vals.py SPDIR OUT.npz NET"""
import sys, time; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
SP, OUT, net = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
spec = json.loads((SP / "spec.json").read_text()); m = load_net(net, spec); t0 = time.time(); R = {k: [] for k in ("deal", "score", "g", "mv", "turn", "act", "kind", "v")}; base = 0
for c in sorted(SP.glob("c*/done")):
    b = load_iteration(c.parent, spec); logs = [x for f in read_logs(c.parent) for x in f]
    v = value(m, b["obs"], b["sp"].astype(np.int64), b["nsp"].astype(np.int64))
    for k, x in (("deal", np.array([x[0] for x in logs], np.uint64)), ("score", np.array([x[2][0] for x in logs], np.float32)), ("g", b["game"].astype(np.int32) + base), ("mv", b["mover"].astype(np.int8)),
                 ("turn", b["obs"][:, 0].astype(np.int16)), ("act", b["obs"][:, 1].astype(np.int8)), ("kind", b["kind"].astype(np.int8)), ("v", v.astype(np.float32))): R[k].append(x)
    base += len(logs)
np.savez(OUT, **{k: np.concatenate(x) for k, x in R.items()}); print(base, "games %.0fs" % (time.time() - t0))
