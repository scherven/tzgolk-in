# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/kind6.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How much c08 uses the name in a block (or attack) option: choices with that kind's rows and card text (a) averaged over
cards, (b) taken from another card, as when the id starts to name the attacker. All block/attack decisions of 3 chunks."""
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
rng=np.random.default_rng(1)
res={}
for c in ('c001','c002','c003'):
    b=load_iteration(Path(R+'lab/sp-c08/'+c),spec)
    sp=Ragged(b['sp'],b['nsp']); lg=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
    for kind,ki,sem in (('block',2,6),('attack',1,5)):
        R0=np.flatnonzero(b['kind']==ki)
        for i in range(0,len(R0),1000):
            r=R0[i:i+1000]
            with torch.no_grad():
                v,rw,_,_=sp.take(r); z=m.trunk(torch.from_numpy(b['obs'][r]),(torch.from_numpy(v),torch.from_numpy(rw)))
                l,row,col,w=lg.take(r); f=torch.from_numpy(b['afeat'][af.take(r)[0]]); act=(f,torch.from_numpy(row),torch.from_numpy(col))
                def lp(ids_flat):
                    ids=torch.zeros(len(r),w,dtype=torch.long); mask=torch.zeros(len(r),w,dtype=torch.bool); ids[row,col]=torch.from_numpy(ids_flat); mask[row,col]=True
                    return m.policy_logits(z,ids,mask,act),mask
                a,mask=lp(l)
                named=(l>=64)&((l-64)%8==sem)
                # (b) every named option of this kind gets the id of another card that is used for this kind somewhere
                pool=np.unique(b['legal'][(b['legal']>=64)&((b['legal'].astype(int)-64)%8==sem)]).astype(np.int64)
                l2=l.copy(); l2[named]=rng.choice(pool,named.sum()); q,_=lp(l2)
                # (a) averaged over 40 draws of other cards
                s=0
                for _ in range(40):
                    l3=l.copy(); l3[named]=rng.choice(pool,named.sum()); s=s+lp(l3)[0]
                av=s/40
                P=torch.log_softmax(a,1)
                for n,x in (('average card',av),('another card',q)):
                    Q=torch.log_softmax(x,1); kl=((P.exp()*(P-Q).masked_fill(~mask,0)).sum(1)).numpy()
                    res.setdefault((kind,n),[]).append(np.stack([(P.argmax(1)==Q.argmax(1)).numpy().astype(float),kl]))
                multi=np.bincount(row[named],minlength=len(r))>1
for k,v in res.items():
    x=np.concatenate(v,1); f=lambda y:'%.3f ±%.3f'%(y.mean(),1.96*y.std()/len(y)**.5); print(k[0],'options named after',k[1]+': same choice',f(x[0]),'KL',f(x[1]),'n=%d'%x.shape[1])
