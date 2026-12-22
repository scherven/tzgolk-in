"""Check: recover the rollouts' mean outcome from the improved policy of a k=1 search."""
import sys, json
from pathlib import Path
import numpy as np, torch
R=Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in')
sys.path.insert(0,str(R/'selfplay/train'))
from model import Net
from shards import load_iteration, Ragged
from safetensors.torch import load_file
spec=json.loads((R/'mtg/data.nosync/lab/sp-c08/spec.json').read_text())
net=Net(spec,width=256,blocks=6,head=128)
sd=load_file(str(R/'mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors'))
print(net.load_state_dict(sd,strict=False).missing_keys)
ent=np.fromfile(R/'mtg/data.nosync/runs/bridge-play/entities.f32',dtype=np.float32).reshape(spec['entity']['n_rows'],-1)
net.set_entities(ent); net.eval()
b=load_iteration(Path(sys.argv[1]),spec)
N=len(b['act']); rows=np.arange(N)
L=Ragged(b['legal'].astype(np.int64),b['nlegal']); A=Ragged(b['afeat'],b['nlegal']); S=Ragged(b['sp'],b['nsp']); T=Ragged(b['target'],b['nlegal'])
f,row,col,W=L.take(rows)
ids=np.zeros((N,W),np.int64); ids[row,col]=f; mask=np.zeros((N,W),bool); mask[row,col]=True
sv,sr,_,_=S.take(rows)
with torch.no_grad():
    z,v,_,_=net(torch.from_numpy(b['obs']),None,None,(torch.from_numpy(sv),torch.from_numpy(sr)))
    lg=net.policy_logits(z,torch.from_numpy(ids),torch.from_numpy(mask),(torch.from_numpy(A.take(rows)[0]),torch.from_numpy(row),torch.from_numpy(col)))
    lp=torch.log_softmax(lg.double(),1).numpy()
v=v.numpy()
print('parity',np.abs(lp[rows,b['act']]-b['logp']).max())
n=16; cs=1.0
tg=np.zeros((N,W)); tg[row,col]=b['target']
has=b['hastgt']
print('searched',has.sum(),'of',N)
out=[]
for i in np.nonzero(has)[0]:
    k=b['nlegal'][i]; d=np.log(np.maximum(tg[i,:k],1e-300))-lp[i,:k]
    # the visited action is the odd one out: d = c + delta for it, c for the rest
    rv=v[i,0]-v[i,1]
    best=None
    for c in range(k):
        o=[j for j in range(k) if j!=c]
        m=np.median(d[o]); delta=d[c]-m
        spread=np.abs(d[o]-m).max() if len(o)>1 else 0
        x=delta/((50+n)*cs)*(1+n)      # q - rv
        q=rv+x
        lat=q*n/2; err=abs(lat-round(lat))  # q = 2*(w-l)/n
        out_ok=(abs(q)<=2+1e-3)
        cand=(spread+err*0.1 if out_ok else 9e9, err, spread, c, q)
        if best is None or cand<best: best=cand
    out.append((i,k,best[3],best[4],best[1],best[2],rv))
o=np.array(out); np.set_printoptions(precision=4,suppress=True,linewidth=150)
print(o[:30])
print('max lattice err',o[:,4].max(),'max spread',o[:,5].max())
print('corr of root value with q',np.corrcoef(o[:,3],o[:,6])[0,1])
