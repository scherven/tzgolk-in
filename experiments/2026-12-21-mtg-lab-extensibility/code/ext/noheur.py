# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/noheur.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Copies of a play net that see the same average heuristic score for every option (Test K), and how often they
choose like the original, by kind of decision, on 12,000 recorded FDN decisions."""
import json, sys, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from safetensors import safe_open
from safetensors.torch import load_file, save_file
from pathlib import Path
from model import Net
from shards import load_shard, Ragged
torch.set_num_threads(2)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(R+'lab/sp-c08/spec.json')); scale=spec['action_scale']
b=load_shard(Path(R+'lab/sp-c08/c001/s00'),spec); mean=float(b['afeat'][:,66].mean()); print('mean byte 66: %.1f'%mean,'sd %.1f'%b['afeat'][:,66].std())
def cut(src,dst):
    sd=load_file(src)
    with safe_open(src,'np') as f: meta=f.metadata()
    w=sd['act1.weight'].clone(); sd['act1.bias']=sd['act1.bias']+w[:,66]*mean*scale[66]; w[:,66]=0; sd['act1.weight']=w
    save_file({k:v.contiguous() for k,v in sd.items()},dst,metadata=meta)
for s,d in ((R+'runs/bridge-play/nets/i01960.safetensors','c08-fdn-noheur'),(E+'nets/c08-dsk-mean.safetensors','c08-dsk-mean-noheur'),(R+'runs/bridge-play/nets/i00000.safetensors','gae08-fdn-noheur')): cut(s,E+f'nets/{d}.safetensors')
rng=np.random.default_rng(1); N=min(12000,len(b['act'])); rows=np.sort(rng.choice(len(b['act']),N,replace=False)); kinds=b['kind'][rows]
sp=Ragged(b['sp'],b['nsp']); lg=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
def setup(p):
    m=Net(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64); m.load_state_dict(load_file(p),strict=False)
    m.set_entities(np.fromfile(E+'ent-FDN.f32',dtype=np.float32)); return m.eval()
def run(m):
    top,lps=[],[]
    with torch.no_grad():
        for i in range(0,N,1000):
            r=rows[i:i+1000]; v,rw,_,_=sp.take(r); z=m(torch.from_numpy(b['obs'][r]),sp=(torch.from_numpy(v),torch.from_numpy(rw)))[0]
            l,row,col,w=lg.take(r); ids=torch.zeros(len(r),w,dtype=torch.long); mask=torch.zeros(len(r),w,dtype=torch.bool); ids[row,col]=torch.from_numpy(l); mask[row,col]=True
            x=torch.log_softmax(m.policy_logits(z,ids,mask,(torch.from_numpy(b['afeat'][af.take(r)[0]]),torch.from_numpy(row),torch.from_numpy(col))),1)
            top.append(x.argmax(1).numpy()); lps.append((x,mask))
    return np.concatenate(top),lps
heur=[]
for i in range(0,N,1000):
    r=rows[i:i+1000]; l,row,col,w=lg.take(r); h=np.full((len(r),w),-1.0); h[row,col]=b['afeat'][af.take(r)[0]][:,66]; heur.append(h.argmax(1))
heur=np.concatenate(heur)
base,bl=run(setup(R+'runs/bridge-play/nets/i01960.safetensors')); cutn,cl=run(setup(E+'nets/c08-fdn-noheur.safetensors'))
g,_=run(setup(R+'runs/bridge-play/nets/i00000.safetensors')); gc,_=run(setup(E+'nets/gae08-fdn-noheur.safetensors'))
kl=np.concatenate([((p.exp()*m)*(p-q).masked_fill(~m,0)).sum(1).numpy() for (p,m),(q,_) in zip(bl,cl)])
def line(n,k):
    f=lambda x:'%.3f ±%.3f'%(x[k].mean(),1.96*x[k].std()/k.sum()**.5)
    print('%-9s n=%5d  same choice without the score: c08 %s, gae08 %s | KL %s | c08 = heuristic %s, without the score %s'%(n,k.sum(),f((base==cutn).astype(float)),f((g==gc).astype(float)),f(kl),f((base==heur).astype(float)),f((cutn==heur).astype(float))))
line('all',np.ones(N,bool))
for i,n in enumerate(spec['kind_names']): line(n,kinds==i)
