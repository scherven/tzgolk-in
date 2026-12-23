"""parity.py SPEC STATE NET SHARDS ENTITIES: reads what `aky-play collect` wrote as the trainer does and compares the
log-probability Rust recorded for each move with PyTorch's for the same row. Trains nothing."""
import json, sys
import numpy as np, torch, torch.nn.functional as F
from pathlib import Path
sys.path.insert(0, 'selfplay/train')
from shards import load_iteration, Ragged
from model import Net
from safetensors.numpy import load_file
torch.set_num_threads(2)
spec = json.load(open(sys.argv[1])); st = torch.load(sys.argv[2], weights_only=False, map_location='cpu')
print('state keys', list(st)[:12], 'arch', st['arch'])
m = Net(spec, **st['arch']); m.load_state_dict(st['model']); m.eval()
m.set_entities(np.fromfile(sys.argv[5], np.float32).reshape(spec['entity']['n_rows'], -1))
f = load_file(sys.argv[3]); sd = m.state_dict()
same = [k for k in f if k in sd and tuple(sd[k].shape) == f[k].shape]
print('weights in both', len(same), 'of', len(f), 'largest difference', max(float(np.abs(sd[k].numpy() - f[k]).max()) for k in same))
b = load_iteration(Path(sys.argv[4]), spec); n = len(b['act'])
print('rows', n, 'games', b['n_games'], 'legal per row', round(float(b['nlegal'].mean()), 2), 'style' in b)
leg, af, sp = Ragged(b['legal'].astype(np.int64), b['nlegal']), Ragged(b['afeat'], b['nlegal']) if 'afeat' in b else None, Ragged(b['sp'], b['nsp']) if 'sp' in b else None
worst, bad = 0.0, 0
t = torch.from_numpy
with torch.no_grad():
    for i in range(0, n, 2048):
        r = np.arange(i, min(i + 2048, n)); ids_f, row, col, L = leg.take(r)
        ids = np.zeros((len(r), L), np.int64); ids[row, col] = ids_f; mask = np.zeros((len(r), L), bool); mask[row, col] = True
        s = None
        if sp is not None: v, ri, _, _ = sp.take(r); s = (t(v), t(ri))
        z = m.trunk(t(b['obs'][r]), s, t(b['style'][r]) if 'style' in b and st['arch'].get('styles') else None)
        lp = F.log_softmax(m.policy_logits(z, t(ids), t(mask), None if af is None else (t(af.take(r)[0]), t(row), t(col))), 1)
        d = np.abs(lp.gather(1, t(b['act'][r])[:, None])[:, 0].numpy() - b['logp'][r]); worst = max(worst, float(d.max())); bad += int((d > 1e-3).sum())
print('largest |log-prob Rust - PyTorch|', worst, 'rows over 1e-3', bad)
