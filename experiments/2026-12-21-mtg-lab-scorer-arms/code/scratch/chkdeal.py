import sys; sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad")
from vlib import *
c = sorted((LAB / "sp-c08").glob("c*/done"))[:2]
for f in c:
    L = [x for g in read_logs(f.parent) for x in g][:1000]; d = np.array([x[0] for x in L], np.uint64); a, b = pair_of(d, 3456); arm = np.stack([a // 1152, b // 1152]); print(f.parent.name, d[:4], "distinct", len(np.unique(d)), "arm pairs", np.bincount(arm[0] * 3 + arm[1], minlength=9))
