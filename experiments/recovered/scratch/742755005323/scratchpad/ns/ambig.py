"""How often can the MLP's inputs not say which creature carries a state?"""
import sys
from pathlib import Path
import numpy as np
R = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/sp-c08')
chunks = [R / f'c{i:03d}' for i in range(3)]
n = dict(dec=0, any_mod=0, amb=0, combat=0, attached=0, attached_amb=0, stack=0, stack_target=0, dup=0, sick=0)
seen = {}
allrows = []
for c in chunks:
    for s in sorted(c.glob('s0*')):
        tn = np.fromfile(s / 'tok.n.u16', np.uint16).astype(int); f = np.fromfile(s / 'tok.f.i8', np.int8).reshape(-1, 26); i = np.fromfile(s / 'tok.id.u16', np.uint16)
        kind = np.fromfile(s / 'kind.u8', np.uint8)
        allrows.append((tn, f, i, kind))
# printed P/T: the commonest (power, toughness) of a card in hand (never modified there)
pt = {}
for tn, f, i, _ in allrows:
    m = (f[:, 0] == 0) & ((f[:, 19] & 1) == 1)
    for k, p, t in zip(i[m], f[m, 5], f[m, 6]): pt[int(k)] = (int(p), int(t))
P = np.full((65536, 2), 127, np.int16)
for k, v in pt.items(): P[k] = v
for tn, f, i, kind in allrows:
    row = np.repeat(np.arange(len(tn)), tn); N = len(tn)
    cr = (f[:, 0] == 1) & ((f[:, 19] & 1) == 1)
    known = P[i, 0] != 127
    mod = cr & ((f[:, 7] > 0) | (f[:, 8] > 0) | (f[:, 9] > 0) | (known & ((f[:, 5] != P[i, 0]) | (f[:, 6] != P[i, 1]))))
    key = row * 2 + f[:, 1]
    # several different creature cards on that side
    k = key[cr]; ids = i[cr].astype(np.int64)
    u = np.unique(np.stack([k, ids], 1), axis=0); ncards = np.bincount(u[:, 0], minlength=2 * N)
    msd = np.bincount(key[mod], minlength=2 * N) > 0
    amb = (msd & (ncards > 1)).reshape(N, 2).any(1)
    att = cr & np.isin(np.arange(len(f)), [])  # filled below
    host = (f[:, 17] >= 0) & (f[:, 0] == 1)
    ah = np.zeros(N, bool); ah[row[host]] = True
    n['dec'] += N; n['any_mod'] += msd.reshape(N, 2).any(1).sum(); n['amb'] += amb.sum()
    n['combat'] += (np.bincount(row[f[:, 12] > 0], minlength=N) > 0).sum()
    n['attached'] += ah.sum(); n['attached_amb'] += (ah & (ncards.reshape(N, 2).max(1) > 1)).sum()
    n['stack'] += (np.bincount(row[f[:, 24] > 0], minlength=N) > 0).sum()
print({k: (v if k == 'dec' else round(v / n['dec'], 3)) for k, v in n.items()})
