# Copied verbatim from mtg/data.nosync/lab/ppo-noise/signal_dir.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Where does the consistent part of a PPO update point? In policy space
(sqrt(pi0) x change of log pi on 16k held-out decisions, as ppo_steps.py
function): the mean of the independent updates from c08 against the way from
c08 to the averaged net and back to earlier checkpoints.
usage: signal_dir.py UPD-DIR [REF]   (after ppo_steps.py function --ref REF)"""
import sys, json
from pathlib import Path
import numpy as np
REPO = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
sys.path.insert(0, str(REPO / "mtg/tools"))
from ppo_noise import *  # noqa
from safetensors.torch import load_file
U, ref = Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else "19"
F = np.load(U / "f.npy").astype(np.float64)
dev = device()
NETS = RUN / "nets"
m = load_net(str(NETS / "i01960.safetensors"), dev)
ch = Chunk(chunk_dirs(REPO / "mtg/data.nosync/lab/sp-c08", ref)[0], m.spec, dev)
rows = np.sort(np.random.default_rng(5).choice(ch.n, 16384, replace=False))
def lps():
    out = []
    with torch.no_grad():
        for i in range(0, len(rows), 4096):
            lp, mask, _ = ch.fwd(m, rows[i:i + 4096]); out.append(lp[mask])
    return torch.cat(out).cpu().numpy().astype(np.float64)
l0 = lps(); s = np.sqrt(np.exp(l0) / len(rows))
assert len(l0) == F.shape[1]
K = len(F); S = F.sum(0)
u = (S @ S - (F ** 2).sum()) / (K * (K - 1))
print(f"{U.name}: {K} updates, signal^2 {u:.2e}, noise^2 {(F ** 2).sum(1).mean() - u:.2e} (2 KL units)")
nets = {"average i1060-i1960": REPO / "mtg/data.nosync/lab/nets/avg-1060-1960.safetensors", "average i1770-i1960": REPO / "mtg/data.nosync/lab/nets/avg-1770-1960.safetensors"}
nets |= {f"i{i:05d}": NETS / f"i{i:05d}.safetensors" for i in (1950, 1940, 1930, 1910, 1860, 1760, 1560, 1000)}
out = {}
for name, f in nets.items():
    m.load_state_dict(load_file(str(f)), strict=False)
    d = s * (lps() - l0)
    pr = F @ d / (d @ d)  # per update: how far along the way to that net
    sd = pr.std(ddof=1) / np.sqrt(K)
    cos2 = (pr.mean() ** 2 - sd ** 2) * (d @ d) / u  # share of the signal's square along this line, noise removed
    out[name] = [float(d @ d), float(pr.mean()), float(1.96 * sd), float(cos2)]
    print(f"to {name:22s} |way|^2 {d @ d:.3f}  one update goes {100 * pr.mean():+.2f}% +- {196 * sd:.2f}% of the way; {100 * cos2:.0f}% of the signal^2 lies along it", flush=True)
(U / "signal_dir.json").write_text(json.dumps(out, indent=1))
