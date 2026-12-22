# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a50a9de5bbb658e7e.jsonl
# subagent 'Resume network training work (session 3, 2026-09-09 21:40-23:09 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-10T02:08:30.966Z Bash toolu_01BoY98XkyEeqY7efz81RVHx
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs && S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
PYTHONPATH=train nice -n 15 train/.venv/bin/python - "$S/replay7" <<'PY'
import sys, numpy as np
sys.path.insert(0, "train")
from replay import Buffer
buf = Buffer.open(sys.argv[1], holdout=0.05)
d = buf.sample(200_000, np.random.default_rng(3))
rv, z, pk = d["root_value"], d["z_rel"], d["policy_kind"]
print("root_value shape", rv.shape, "dtype", rv.dtype)
print("  finite            :", np.isfinite(rv).all())
print("  all-zero rows     : %.2f%%" % (100*(np.abs(rv).sum(1)==0).mean()))
print("  rowsum |mean|     : %.5f  (a centred per-seat value should sum ~0)" % np.abs(rv.sum(1)).mean())
print("  sd                : %.4f   (z_rel sd %.4f)" % (rv.std(), z.std()))
print("  range             : %.3f .. %.3f" % (rv.min(), rv.max()))
for k in (0,1,2):
    m = pk==k
    if m.sum(): print(f"  policy_kind={k}: {m.mean()*100:5.1f}% of rows, all-zero root_value {100*(np.abs(rv[m]).sum(1)==0).mean():.2f}%")
ok = np.abs(rv).sum(1)>0
print("  corr(root_value, z_rel) on non-zero rows: %.4f" % np.corrcoef(rv[ok].ravel(), z[ok].ravel())[0,1])
print("  rmse(root_value, z_rel)                 : %.4f" % np.sqrt(((rv[ok]-z[ok])**2).mean()))
PY
