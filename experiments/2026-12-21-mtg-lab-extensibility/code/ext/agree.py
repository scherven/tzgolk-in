# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/agree.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How much the policy of a carried net differs from the original on the original's own FDN decisions."""
import json, sys, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from model import Net
from shards import load_shard, Ragged
from safetensors.torch import load_file
from pathlib import Path
torch.set_num_threads(2)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(R+'lab/sp-c08/spec.json'))
b=load_shard(Path(R+'lab/sp-c08/c000/s00'),spec)
rng=np.random.default_rng(0)
N=min(6000,len(b['act'])); rows=np.sort(rng.choice(len(b['act']),N,replace=False))
def setup(net):
    m=Net(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64)
    sd=load_file(net); miss=m.load_state_dict(sd,strict=False); assert not miss.unexpected_keys
    t=np.fromfile(E+'ent-FDN.f32',dtype=np.float32); m.set_entities(t); m.eval(); return m
sp=Ragged(b['sp'],b['nsp']); lg=Ragged(b['legal'].astype(np.int64),b['nlegal'])
af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
def logits(m):
    out=[]
    with torch.no_grad():
        for i in range(0,N,1000):
            r=rows[i:i+1000]
            v,rw,_,_=sp.take(r); obs=torch.from_numpy(b['obs'][r])
            z,val,_,_=m(obs,sp=(torch.from_numpy(v),torch.from_numpy(rw)))
            l,row,col,w=lg.take(r); ids=torch.zeros(len(r),w,dtype=torch.long); mask=torch.zeros(len(r),w,dtype=torch.bool)
            ids[row,col]=torch.from_numpy(l); mask[row,col]=True
            fi=af.take(r)[0]
            x=m.policy_logits(z,ids,mask,(torch.from_numpy(b['afeat'][fi]),torch.from_numpy(row),torch.from_numpy(col)))
            out.append((torch.log_softmax(x,1),mask,val[:,0]-val[:,1]))
    return out
base=logits(setup(R+'runs/bridge-play/nets/i01960.safetensors'))
# check against the recorded log-probabilities
acts=b['act'][rows]; lp=[]
for i,(x,mask,_) in enumerate(base):
    r=rows[i*1000:(i+1)*1000]; lp.append(x[np.arange(len(r)),b['act'][r]].numpy())
print('recorded logp vs recomputed, max abs diff %.4f'%np.abs(np.concatenate(lp)-b['logp'][rows]).max())
heur=[]
for i in range(0,N,1000):
    r=rows[i:i+1000]; l,row,col,w=lg.take(r); fi=af.take(r)[0]
    h=np.full((len(r),w),-1.0); h[row,col]=b['afeat'][fi][:,66]; heur.append(h.argmax(1))
kinds=b['kind'][rows]
print('%-26s %8s %8s %8s %8s'%('net','top-1 =','KL(c08||x)','entropy','value r'))
def stats(name,xs):
    ag=[];kl=[];en=[];va=[];vb=[]
    for (p,mask,v),(q,_,u) in zip(base,xs):
        ag.append((p.argmax(1)==q.argmax(1)).float()); P=p.exp()*mask
        kl.append((P*(p-q).masked_fill(~mask,0)).sum(1)); en.append(-((q.exp()*mask)*q.masked_fill(~mask,0)).sum(1)); va.append(v);vb.append(u)
    ag=torch.cat(ag);kl=torch.cat(kl);en=torch.cat(en)
    print('%-26s %8.3f %8.3f %8.3f %8.2f   +-%.3f / %.3f'%(name,ag.mean(),kl.mean(),en.mean(),np.corrcoef(torch.cat(va),torch.cat(vb))[0,1],1.96*ag.std()/N**.5,1.96*kl.std()/N**.5),flush=True)
stats('c08',base)
hh=np.concatenate([(p.argmax(1).numpy()==h).astype(float) for (p,_,_),h in zip(base,heur)])
print('c08 top choice = heuristic top choice: %.3f'%hh.mean(), 'mean legal',b['nlegal'][rows].mean())
for n in ['c08-fdn-forget-zero','c08-fdn-forget-mean','c08-fdn-forget-near','c08-fdn-forget-random','c08-fdn-notext','c08-fdn-blind']:
    stats(n,logits(setup(E+'nets/'+n+'.safetensors')))
stats('gae08',logits(setup(R+'runs/bridge-play/nets/i00000.safetensors')))
