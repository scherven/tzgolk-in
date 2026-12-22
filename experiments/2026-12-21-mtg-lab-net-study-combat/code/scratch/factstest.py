"""CPU test: the fact table lines up with the moves; a net with facts trains; c08's trunk starts from q = 0."""
import sys, time
sys.path.insert(0, '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np, torch
import net_study as S, net_study_combat as C
from net_study_tokens import COL, load_tokens
torch.set_num_threads(2)
spec, cpu = S.load_spec(), torch.device('cpu')
g = S.Games([S.LAB / "sp-c08/c000", S.LAB / "sp-c08/c001"], spec, cpu, policy=True)
where, T = C.fact_table(g)
print("moves", len(where), "with facts", (where > 0).float().mean().item(), "table", tuple(T.shape))
# by hand: for blocks with one pair, damage stopped > 0 iff the attacker has power (no trample)
t = load_tokens(g)
pn, po, pr = t["pair_n"], t["pair_off_t"].numpy(), t["pair_t"].numpy()
f, off = t["f"].numpy(), t["off"].numpy()
stop = 2 + [x for v in C.BLOCK_FACTS.values() for x in v].index("damage stopped")
sent = 2 + sum(map(len, C.BLOCK_FACTS.values())) + [x for v in C.ATTACK_FACTS.values() for x in v].index("power sent")
rng = np.random.default_rng(0); bad = n = 0
for r in rng.choice(np.flatnonzero(g.kind == 2), 1500, replace=False):
    for m in range(g.legal.off[r], g.legal.off[r + 1]):
        x, y = pr[po[m]]
        if y < 0: continue
        P = max(0, f[off[r] + y, COL["power"]])
        n += 1; bad += (T[where[m], stop].item() > 0) != (P > 0)
print("block moves checked", n, "disagree", bad)
bad = n = 0
for r in rng.choice(np.flatnonzero(g.kind == 1), 1500, replace=False):
    for m in range(g.legal.off[r], g.legal.off[r + 1]):
        q = pr[po[m]:po[m] + pn[m]]
        s = sum(max(0, f[off[r] + x, COL["power"]]) for x, y in q if x >= 0 and y < 0)
        n += 1; bad += (T[where[m], sent].item() > 0) != (s > 0)
print("attack moves checked", n, "disagree", bad)
st = S.Study(cpu); te = st.teacher(g)
rows = np.arange(5000, 5600); r = torch.from_numpy(rows)
for k in (dict(facts=1, inputs="ents"), dict(init="c08", inputs="full")):
    cfg = {**S.CFG, "task": "adv", "name": "x", "width": 256, **k}
    m = S.make(cfg, spec, cpu)
    lg, mask, act, at = m.logits(g, rows, r, m.z(g, rows, r, False))
    print(k, "largest |q| at the start", lg.masked_fill(~mask, 0).abs().max().item(), "features", act[0].shape)
    lg.masked_fill(~mask, 0).pow(2).sum().backward()
