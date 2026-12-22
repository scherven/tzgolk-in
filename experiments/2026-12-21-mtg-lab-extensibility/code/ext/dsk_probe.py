# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/dsk_probe.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""c08 carried to DSK, on its own DSK games: confidence and overlap with the heuristic, against c08 at home."""
import json, sys, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from model import Net
from shards import load_iteration, load_shard, Ragged
from safetensors.torch import load_file
from pathlib import Path
torch.set_num_threads(2)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
def run(F,b,net,N=5000):
    spec=json.load(open(E+f'spec-{F}.json'))
    m=Net(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64); m.load_state_dict(load_file(net),strict=False)
    m.set_entities(np.fromfile(E+f'ent-{F}.f32',dtype=np.float32)); m.eval()
    rng=np.random.default_rng(0); rows=np.sort(rng.choice(len(b['act']),min(N,len(b['act'])),replace=False))
    sp=Ragged(b['sp'],b['nsp']); lg=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
    ent=[];top=[];agr=[];kind=[];ln=[];pas=[]
    with torch.no_grad():
        for i in range(0,len(rows),1000):
            r=rows[i:i+1000]; v,rw,_,_=sp.take(r)
            z,_,_,_=m(torch.from_numpy(b['obs'][r]),sp=(torch.from_numpy(v),torch.from_numpy(rw)))
            l,row,col,w=lg.take(r); ids=torch.zeros(len(r),w,dtype=torch.long); mask=torch.zeros(len(r),w,dtype=torch.bool); ids[row,col]=torch.from_numpy(l); mask[row,col]=True
            fi=af.take(r)[0]; f=b['afeat'][fi]
            x=torch.log_softmax(m.policy_logits(z,ids,mask,(torch.from_numpy(f),torch.from_numpy(row),torch.from_numpy(col))),1)
            p=(x.exp()*mask).numpy(); ent.append(-(p*np.where(p>0,np.log(np.maximum(p,1e-12)),0)).sum(1)); c=p.argmax(1); top.append(p.max(1))
            h=np.full((len(r),w),-1.0); h[row,col]=f[:,66]; agr.append(h[np.arange(len(r)),c]==h.max(1)); ln.append(b['nlegal'][r]); pas.append((ids.numpy()[np.arange(len(r)),c]==0)&(ids.numpy()==0).any(1)|False)
    ent,top,agr,ln=map(np.concatenate,(ent,top,agr,ln)); 
    ci=lambda a:1.96*a.std()/len(a)**.5
    print(f'{F} {Path(net).stem:22s} n {len(ent)} entropy {ent.mean():.3f}+-{ci(ent):.3f}  mean top prob {top.mean():.3f}  same as heuristic best {agr.mean():.3f}+-{ci(agr):.3f}  legal {ln.mean():.2f}',flush=True)
b=load_shard(Path(R+'lab/sp-c08/c000/s00'),json.load(open(E+'spec-FDN.json')))
for n in (R+'runs/bridge-play/nets/i01960.safetensors',R+'runs/bridge-play/nets/i00000.safetensors',E+'nets/c08-fdn-forget-mean.safetensors',E+'nets/c08-fdn-blind.safetensors'): run('FDN',b,n)
b=load_iteration(Path(E+'sp-dsk-test'),json.load(open(E+'spec-DSK.json')))
for n in ('c08-dsk-mean','c08-dsk-near','c08-dsk-zero','c08-dsk-random','c08-dsk-blind','gae08-dsk-mean'): run('DSK',b,E+f'nets/{n}.safetensors')
