# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/draft_scorer.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How much of the drafter i03080 is 'take what the scorer values, in my colours'? Copies of its picks from set-free inputs,
with and without the scorer's weight of each card, and with a free vector per card. Held out: whole drafts."""
import json, sys, time, numpy as np, torch, torch.nn as nn, torch.nn.functional as F
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from pathlib import Path
from shards import load_iteration, Ragged
torch.set_num_threads(2); torch.manual_seed(0)
DEV='mps' if len(sys.argv)<2 else sys.argv[1]
if DEV=='mps': torch.mps.set_per_process_memory_fraction(0.25)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(E+'spec-draft-FDN.json')); b=load_iteration(Path(E+'draft-fdn-big'),spec); N=len(b['act'])
names=['']+json.load(open(E+'cache/names-set-FDN.json')); V=len(names)
W={k:json.load(open(R+f'bridge/{k}.json'))['model']['weights'] for k in ('s-current','s0')}
off=np.r_[0,np.cumsum(b['nlegal'])]; L=int(b['nlegal'].max()); D=b['afeat'].shape[1]
col=np.arange(len(b['legal']))-np.repeat(off[:-1],b['nlegal']); row=np.repeat(np.arange(N),b['nlegal'])
ids=np.zeros((N,L),int); ids[row,col]=b['legal']; mask=np.zeros((N,L),bool); mask[row,col]=True
af=np.zeros((N,L,D),np.float32); af[row,col]=b['afeat']*np.array(spec['action_scale'],np.float32)
obs=b['obs'].astype(np.float32)*np.array(spec['obs_scale'],np.float32)
so=np.r_[0,np.cumsum(b['nsp'])]; srow=np.repeat(np.arange(N),b['nsp']); card,slot=b['sp']//3,b['sp']%3
feat=np.fromfile(E+'ent-FDN.f32',dtype=np.float32).reshape(-1,5382)[:-1,:40]   # col 1..5 = pips per colour
def extra(w):
    """per candidate: its weight, its rank in the pack; per state: sum of the pool's weights per colour, of the pack passed on"""
    x=np.array([w.get(n,0.0) for n in names],np.float32); x=x/x[1:].std()
    P=np.zeros((N,5),np.float32); 
    p=slot==0
    for c in range(5): np.add.at(P[:,c],srow[p],np.maximum(x[card[p]],0)*(feat[card[p],1+c]>0))
    S=np.zeros((N,5),np.float32); q=slot==2
    for c in range(5): np.add.at(S[:,c],srow[q],np.maximum(x[card[q]],0)*(feat[card[q],1+c]>0))
    cw=x[ids]*mask; best=np.where(mask,cw,-9).max(1,keepdims=True)
    return np.stack([cw,(cw-best)*mask],2), np.concatenate([P,S/3],1)
# the drafter's choice at the policy's own argmax would need its net; the picks are sampled, so compare with its log-probs' best where known
from model import Net
from safetensors.torch import load_file
s2=dict(spec); m=Net(s2,width=256,blocks=6,head=128,residual=True); m.load_state_dict(load_file(R+'runs/bridge-draft/nets/i03080.safetensors'),strict=False); m.set_entities(np.fromfile(E+'ent-FDN.f32',dtype=np.float32)); m.to(DEV).eval()
sp=Ragged(b['sp'],b['nsp']); T=np.zeros((N,L),np.float32)
with torch.no_grad():
    for i in range(0,N,4000):
        r=np.arange(i,min(N,i+4000)); v,rw,_,_=sp.take(r); z,_,_,_=m(torch.from_numpy(b['obs'][r]).to(DEV),sp=(torch.from_numpy(v).to(DEV),torch.from_numpy(rw).to(DEV)))
        rr,cc=np.nonzero(mask[r]); at=(off[r][rr]+cc)
        lg=m.policy_logits(z,torch.from_numpy(ids[r]).to(DEV),torch.from_numpy(mask[r]).to(DEV),(torch.from_numpy(b['afeat'][at]).to(DEV),torch.from_numpy(rr).to(DEV),torch.from_numpy(cc).to(DEV)))
        T[r]=torch.softmax(lg,1).cpu().numpy()
print('decisions',N,'drafts 500; the drafter picks its favourite %.3f of the time'%(T[np.arange(N),b['act']]==T.max(1)).mean(),flush=True)
order=b['obs'][:,0].astype(int)*100+b['obs'][:,1]     # pack, pick
# group by draft: records come seat by seat inside a draft; use the shard's draft number if present
key=[k for k in b if k in ('game','deal','gid','gseed')]; g=b[key[0]] if key else np.arange(N)//(N//500)
u=np.unique(g); rng=np.random.default_rng(0); test=np.isin(g,rng.choice(u,len(u)//5,replace=False)); print('split by',key[:1] or 'position','test decisions',test.sum(),flush=True)
class M(nn.Module):
    def __init__(s,da,do,emb=0,h=128):
        super().__init__(); s.e=nn.Embedding(V,emb) if emb else None; s.pe=nn.Embedding(V*3,64) if emb else None
        s.o=nn.Sequential(nn.Linear(do+(64 if emb else 0),h),nn.ReLU(),nn.Linear(h,h)); s.a=nn.Linear(da+emb,h); s.f=nn.Sequential(nn.ReLU(),nn.Linear(h,h),nn.ReLU(),nn.Linear(h,1))
        if emb: nn.init.normal_(s.pe.weight,std=.02)
    def forward(s,o,a,i,mk,bag=None):
        if s.e is not None: a=torch.cat([a,s.e(i)],2); o=torch.cat([o,bag@s.pe.weight],1)
        return s.f(s.o(o)[:,None]+s.a(a)).squeeze(2).masked_fill(~mk,-1e9)
bagm=None
def run(name,A,O,emb=0):
    global bagm
    tr,te=np.flatnonzero(~test),np.flatnonzero(test); m=M(A.shape[2],O.shape[1],emb).to(DEV); opt=torch.optim.AdamW(m.parameters(),2e-3,weight_decay=1e-3)
    At,Ot,It,Mt,Tt=(torch.from_numpy(x).to(DEV) for x in (A,O,ids,mask,T))
    if emb and bagm is None:
        bagm=torch.zeros(N,V*3); bagm.index_put_((torch.from_numpy(srow),torch.from_numpy(b['sp'].astype(np.int64))),torch.ones(len(srow)),accumulate=True); bagm=bagm.to(DEV)
    def out(r):
        r=torch.from_numpy(np.asarray(r)).to(DEV); return m(Ot[r],At[r],It[r],Mt[r],bagm[r] if emb else None)
    best=None; t=time.time()
    for ep in range(12):
        for r in np.array_split(rng.permutation(tr),len(tr)//1024):
            k=torch.from_numpy(r).to(DEV); l=-(Tt[k]*torch.log_softmax(out(r),1).masked_fill(~Mt[k],0)).sum(1).mean(); opt.zero_grad(); l.backward(); opt.step()
        for q in opt.param_groups: q['lr']*=0.75
    with torch.no_grad(): q=torch.cat([out(r) for r in np.array_split(te,20)])
    s=(q.argmax(1).cpu()==torch.from_numpy(T[te]).argmax(1)).numpy().astype(float); gg=g[te]; per=np.array([s[gg==x].mean() for x in np.unique(gg)])
    pk=b['obs'][te,1]; early=pk<=4
    print('%-44s same card %.3f +-%.3f   first 5 picks of a pack %.3f   (%.0f s)'%(name,s.mean(),1.96*per.std()/len(per)**.5,s[early].mean(),time.time()-t),flush=True)
base=af.copy()
x1,o1=extra(W['s-current']); x0,o0=extra(W['s0'])
cw=np.where(mask,x1[:,:,0],-9e9); s=(cw.argmax(1)==T.argmax(1)); print('always the highest scorer weight: same card %.3f'%s[test].mean())
run('set-free inputs',base,obs)
run('set-free inputs + scorer weight',np.concatenate([base,x1],2),np.concatenate([obs,o1],1))
run('set-free inputs + weight of the first scorer',np.concatenate([base,x0],2),np.concatenate([obs,o0],1))
run('a free vector per card (ceiling)',base,obs,emb=64)
run('a free vector per card + scorer weight',np.concatenate([base,x1],2),np.concatenate([obs,o1],1),emb=64)
