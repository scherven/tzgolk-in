# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/noheur_split2.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Where c08 needs the heuristic's score: decisions with options that only the score tells apart, against all others.
3 chunks (one per shard file read), by kind."""
import json, sys, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from safetensors.torch import load_file
from pathlib import Path
from model import Net
from shards import load_shard, Ragged
torch.set_num_threads(2)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(R+'lab/sp-c08/spec.json')); names=spec['kind_names']; table=np.fromfile(E+'ent-FDN.f32',dtype=np.float32)
def setup(p):
    m=Net(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64); m.load_state_dict(load_file(p),strict=False); m.set_entities(table); return m.eval()
A,B=setup(R+'runs/bridge-play/nets/i01960.safetensors'),setup(E+'nets/c08-fdn-noheur.safetensors')
rows_out=[]
for f in [Path(R+f'lab/sp-c08/{c}/{s}') for c in ('c001','c002') for s in ('s00','s01','s02')]:
    if not f.exists(): continue
    b=load_shard(f,spec); n=len(b['act'])
    sp=Ragged(b['sp'],b['nsp']); lg=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
    # options that look the same but for the score, their place (70) and an unnamed id
    F=b['afeat'].copy(); F[:,66]=0; F[:,70]=0
    ids=b['legal'].astype(np.int64); key=np.where((ids>=64)&(np.repeat(b['kind'],b['nlegal'])!=2),ids,0)
    dec=np.repeat(np.arange(n),b['nlegal'])
    M=np.concatenate([dec[:,None].astype(np.int64),key[:,None],np.frombuffer(np.ascontiguousarray(F).tobytes(),dtype=np.int64).reshape(len(F),-1)],1)
    _,inv,cnt=np.unique(M,axis=0,return_inverse=True,return_counts=True); inv=inv.ravel()
    twin=cnt[inv]>1
    # twins whose score differs
    s=b['afeat'][:,66].astype(int); lo=np.full(len(cnt),999); hi=np.full(len(cnt),-1); np.minimum.at(lo,inv,s); np.maximum.at(hi,inv,s)
    only=np.zeros(n,bool); only[dec[twin&(hi[inv]>lo[inv])]]=True
    with torch.no_grad():
        for i in range(0,n,1000):
            r=np.arange(i,min(n,i+1000)); v,rw,_,_=sp.take(r); l,row,col,w=lg.take(r)
            I=torch.zeros(len(r),w,dtype=torch.long); K=torch.zeros(len(r),w,dtype=torch.bool); I[row,col]=torch.from_numpy(l); K[row,col]=True
            act=(torch.from_numpy(b['afeat'][af.take(r)[0]]),torch.from_numpy(row),torch.from_numpy(col)); o=torch.from_numpy(b['obs'][r]); S=(torch.from_numpy(v),torch.from_numpy(rw))
            p=torch.log_softmax(A.policy_logits(A.trunk(o,S),I,K,act),1); q=torch.log_softmax(B.policy_logits(B.trunk(o,S),I,K,act),1)
            kl=((p.exp()*(p-q).masked_fill(~K,0)).sum(1)).numpy()
            rows_out.append(np.stack([b['kind'][r],only[r],(p.argmax(1)==q.argmax(1)).numpy(),kl],1))
X=np.concatenate(rows_out); f=lambda y:'%.3f ±%.3f'%(y.mean(),1.96*y.std()/max(1,len(y))**.5)
print('decisions',len(X))
for k in [None]+list(range(len(names))):
    x=X if k is None else X[X[:,0]==k]
    if not len(x): continue
    for o in (0,1):
        y=x[x[:,1]==o]
        if len(y)>50: print('%-9s %-34s share %.3f  same choice %s  KL %s  share of the total KL %.2f'%('all' if k is None else names[k],'options told apart only by score' if o else 'others',len(y)/len(x),f(y[:,2]),f(y[:,3]),y[:,3].sum()/x[:,3].sum()))
