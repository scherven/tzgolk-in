"""Value-head deck scores for the labelled decks of c00 and c01."""
import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
from v1 import deck_values, obs_templates
import time
net, tag, srcs = sys.argv[1], sys.argv[2], [int(x) for x in sys.argv[3].split(",")]
out = W / f"label-values-{tag}.npz"
z = np.load(W / "labels.npz"); assert [str(x) for x in z["names"]] == NAMES, "column order"
spec = json.loads((LAB / "sp-c08/spec.json").read_text())
m = load_net(net, spec); obs0, mobs = obs_templates()
idx = np.flatnonzero(np.isin(z["src"], srcs)); M = z["deck"][idx]
sz = M.sum(1); print("decks", len(idx), "sizes", np.unique(sz, return_counts=True))
assert (sz == 40).all()
t = time.time(); V0, H = deck_values(m, M, 16, 0, obs0, mobs)
np.savez(out, idx=idx, V0=V0, H=H); print("%.0fs" % (time.time() - t))
