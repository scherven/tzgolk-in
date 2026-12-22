# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/low_score.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How likely c08 is to take a block (or attack) option by the heuristic's score of that option, in its own games at temperature 1."""
import json, sys, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from safetensors.torch import load_file
from pathlib import Path
from model import Net
from shards import load_iteration, Ragged
torch.set_num_threads(2)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(R+'lab/sp-c08/spec.json')); table=np.fromfile(E+'ent-FDN.f32',dtype=np.float32)
m=Net(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64); m.load_state_dict(load_file(R+'runs/bridge-play/nets/i01960.safetensors'),strict=False); m.set_entities(table); m.eval()
out={1:[],2:[]}
for c in ('c001','c002','c003'):
    b=load_iteration(Path(R+'lab/sp-c08/'+c),spec); sp=Ragged(b['sp'],b['nsp']); lg=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
    for ki in (1,2):
        R0=np.flatnonzero(b['kind']==ki)
        for i in range(0,len(R0),1000):
            r=R0[i:i+1000]
            with torch.no_grad():
                v,rw,_,_=sp.take(r); z=m.trunk(torch.from_numpy(b['obs'][r]),(torch.from_numpy(v),torch.from_numpy(rw)))
                l,row,col,w=lg.take(r); F=b['afeat'][af.take(r)[0]]
                I=torch.zeros(len(r),w,dtype=torch.long); K=torch.zeros(len(r),w,dtype=torch.bool); I[row,col]=torch.from_numpy(l); K[row,col]=True
                p=torch.softmax(m.policy_logits(z,I,K,(torch.from_numpy(F),torch.from_numpy(row),torch.from_numpy(col))),1).numpy()[row,col]
            n=F[:,57 if ki==1 else 58] if False else F[:,56]
            out[ki].append(np.stack([F[:,66]/4-8,p,b['nlegal'][r][row],r[row]+1e7*int(c[1:]),F[:,56],F[:,57],F[:,58],F[:,59]],1))
for ki,nm in ((2,'block'),(1,'attack')):
    x=np.concatenate(out[ki]); print(nm,'options',len(x),'decisions',len(np.unique(x[:,3])),'bytes 56-59 seen',[np.unique(x[:,k])[:6].tolist() for k in (4,5,6,7)])
    np.save(E+f'low-{nm}.npy',x)
