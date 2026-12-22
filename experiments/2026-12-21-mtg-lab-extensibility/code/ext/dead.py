# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/dead.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Is the text encoder (ent1 + ReLU) dying during training? Active units per card over the checkpoints of a run."""
import json, numpy as np, torch, os
from safetensors import safe_open
torch.set_num_threads(2)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/'
T={F:torch.from_numpy(np.fromfile(E+f'ent-{F}.f32',dtype=np.float32).reshape(-1,5382))[1:-1] for F in ('FDN','DSK','KTK','M10')}
names={F:json.load(open(E+f'cache/names-set-{F}.json')) for F in T}
B={"Plains","Island","Swamp","Mountain","Forest"}; keep={F:torch.tensor([n not in B for n in names[F]]) for F in T}
def look(f):
    with safe_open(f,'pt') as s: W,b,O,ob=(s.get_tensor(k) for k in ('ent1.weight','ent1.bias','ent_out.weight','ent_out.bias'))
    r=[]
    for F in T:
        h=torch.relu(T[F][keep[F]]@W.T+b); a=h>1e-6
        r.append('%s %.1f/%d/%d'%(F,a.float().sum(1).mean(),(a.sum(1)==0).sum(),a.any(0).sum()))
    return r
print('per set: active units per card / cards with none / units active for any card (of 256)')
for run,its in (('bridge-play',(0,50,100,200,400,700,1060,1500,1960)),('bridge-draft',(0,20,50,100,200,400,800,1600,3080,3890))):
    for i in its:
        f=f'{R}{run}/nets/i{i:05d}.safetensors'
        if os.path.exists(f): print(run,i,'  '.join(look(f)),flush=True)
with safe_open(R+'bridge-play/nets/i01960.safetensors','pt') as s: W,b=s.get_tensor('ent1.weight'),s.get_tensor('ent1.bias')
for F in ('FDN','DSK'):
    h=torch.relu(T[F]@W.T+b); d=[n for n,x in zip(names[F],(h>1e-6).sum(1)) if x==0]; print(F,'cards without any active unit in c08:',len(d),d[:25])
