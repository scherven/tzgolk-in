"""Why did the action critic inside training read so little (q_corr 0.01 to 0.06, against 0.14 offline)?
usage: python qadv_stream.py DATA_DIR NET CRIT_DIR [passes=2] [window=10]
Feeds the 20 chunks (1,000 games each) of a FIXED policy to selfplay/train/qadv.QAdv one at a time, exactly as ppo.py does:
judge the chunk first (never trained on), then learn it. V from CRIT_DIR (cross-fitted). Prints q_corr per chunk.
If this reaches about 0.1, the class learns fine online and the training runs' low figure comes from the run itself (a policy
that moves and grows certain, a critic from random weights). If it stays near 0.02, the online fit is too weak."""
import sys
from pathlib import Path
import numpy as np, torch
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train")); sys.path.insert(0, str(REPO / "mtg" / "tools"))
from ppo_noise import Chunk, chunk_dirs, load_net
from qadv import QAdv, seat_next
data, net, crit = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]); passes = int(sys.argv[4]) if len(sys.argv) > 4 else 2; window = int(sys.argv[5]) if len(sys.argv) > 5 else 10
dev = torch.device("cuda"); m = load_net(net, dev); spec = m.spec
torch.manual_seed(0); Q = QAdv(spec, dev, window=window, passes=passes); out = []
for d in chunk_dirs(data, None):
    ch = Chunk(d, spec, dev); b = ch.b; probs = []
    with torch.no_grad():
        for i in range(0, ch.n, 8192):
            lp, mask, _ = ch.fwd(m, np.arange(i, min(i + 8192, ch.n))); probs.append(lp.exp()[mask])
    v = np.load(crit / f"{d.name}.npy")
    t = lambda x, ty=None: torch.from_numpy(np.ascontiguousarray(x) if ty is None else x.astype(ty)).to(dev)
    B = Q.batch(t(b["obs"]), t(b["hid"]), t(b["afeat"]), t(b["legal"], np.int64), t(b["nlegal"], np.int64), t(b["act"], np.int64), torch.cat(probs),
                seat_next(b["game"], b["mover"], ch.real, v) - v)
    a = Q.judge(B); Q.learn(B)
    ent = float(-(torch.cat(probs) * torch.cat(probs).clamp_min(1e-9).log()).sum() / ch.n)
    out.append(Q.stats.get("q_corr", float("nan")) if a is not None else float("nan"))
    print(f"{d.name} q_corr {out[-1]:.3f} q_sd {Q.stats.get('q_sd', 0):.3f} d_sd {Q.stats.get('d_sd', 0):.3f} loss {Q.stats.get('q_loss', 0):.4f} entropy/decision {ent:.2f}", flush=True)
    del ch
print(f"passes {passes} window {window}: mean q_corr of chunks 10-19 = {np.nanmean(out[10:]):.3f}")
