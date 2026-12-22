# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/agree_draft.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How often do carried drafters take the original's card, on the original's own FDN drafts?"""
import json, sys, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from model import Net
from shards import load_iteration, Ragged
from safetensors.torch import load_file
from pathlib import Path
torch.set_num_threads(2)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(E+'spec-draft-FDN.json')); b=load_iteration(Path(E+'draft-fdn'),spec); N=len(b['act'])
sp=Ragged(b['sp'],b['nsp']); lg=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
def run(net):
    sd=load_file(net); s2=dict(spec)
    if 'ent1.weight' not in sd: s2.pop('entity')
    m=Net(s2,width=256,blocks=6,head=128,residual=True); m.load_state_dict(sd,strict=False)
    if 'entity' in s2: m.set_entities(np.fromfile(E+'ent-FDN.f32',dtype=np.float32))
    m.eval(); out=[]
    with torch.no_grad():
        for i in range(0,N,1000):
            r=np.arange(i,min(N,i+1000)); v,rw,_,_=sp.take(r); z,_,_,_=m(torch.from_numpy(b['obs'][r]),sp=(torch.from_numpy(v),torch.from_numpy(rw)))
            l,row,col,w=lg.take(r); ids=torch.zeros(len(r),w,dtype=torch.long); mask=torch.zeros(len(r),w,dtype=torch.bool); ids[row,col]=torch.from_numpy(l); mask[row,col]=True
            out.append((torch.log_softmax(m.policy_logits(z,ids,mask,(torch.from_numpy(b['afeat'][af.take(r)[0]]),torch.from_numpy(row),torch.from_numpy(col))),1),mask))
    return out
base=run(R+'runs/bridge-draft/nets/i03080.safetensors')
lp=np.concatenate([x[np.arange(len(x)),b['act'][i*1000:i*1000+len(x)]].numpy() for i,(x,_) in enumerate(base)]); print('decisions',N,'parity %.5f'%np.abs(lp-b['logp']).max(),'cards to choose from %.1f'%b['nlegal'].mean())
pick=b['obs'][:,1]
def show(name,xs):
    a=np.concatenate([(p.argmax(1)==q.argmax(1)).numpy() for (p,_),(q,_) in zip(base,xs)]).astype(float)
    kl=np.concatenate([((p.exp()*mk)*(p-q).masked_fill(~mk,0)).sum(1).numpy() for (p,mk),(q,_) in zip(base,xs)])
    e=pick<=4
    print('%-26s same card %.3f +-%.3f  first 5 picks of a pack %.3f   KL %.3f'%(name,a.mean(),1.96*a.std()/N**.5,a[e].mean(),kl.mean()),flush=True)
for n in ('zero','mean','near','random'): show('forget-'+n,run(E+f'nets/d3080-fdn-forget-{n}.safetensors'))
show('no text (ids kept)',run(E+'nets/d3080-fdn-notext.safetensors')) if __import__('os').path.exists(E+'nets/d3080-fdn-notext.safetensors') else None
show('card-blind',run(E+'nets/d3080-fdn-blind.safetensors'))
show('pretrained on human picks',run(R+'pretrain/fdn-pick/net.safetensors'))
