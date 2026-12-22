import sys, shutil, time
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch, net_study as S, net_study_tokens as K
torch.set_num_threads(2)
d=Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/real/c000')
if not d.exists():
    d.mkdir(parents=True)
    for k in ('s00','s01'): shutil.copytree(S.LAB/'sp-c08/c000'/k,d/k)
    (d/'done').write_text('')
spec=S.load_spec(); g=S.Games([d],spec,torch.device('cpu'),0,120,True); print(g.n, len(g.games))
t=K.load_tokens(g); print('tokens mean',t['n'].mean(),'max',t['n'].max(),'pairs',len(t['pair']),'of',len(t['act']))
tn=S.load_net(S.C08,spec,'cpu'); lp,p=S.policy_of(tn,g); from shards import Ragged; T=Ragged(lp,g.nlegal.astype(np.int64))
print('parity',np.abs(lp[g.legal.off[:-1]+g.act]-g.logp).max())
# tokens agree with the dense bytes: creature counts, tapped, power
f=t['f'].numpy(); off=t['off'].numpy(); n=t['n']
bad=0
for i in np.random.default_rng(0).choice(g.n,300,replace=False):
    F_=f[off[i]:off[i]+n[i]]; cr=(F_[:,0]==1)&((F_[:,19]&1)==1)
    for side,b in ((1,48),(0,72)):
        m=cr&(F_[:,1]==side); o=g.obs_np[i]
        bad+= o[b+7]!=m.sum() or o[b+9]!=min(255,max(0,F_[m,5].astype(int)).sum() if False else np.maximum(F_[m,5].astype(int),0).sum())
print('dense vs tokens mismatches (creature count or power) in 600 sides:',bad)
for tok in ({}, {"kind":"pool"}, {"act":1,"ids":1,"bags":"all"}, {"act":1,"dense":0,"mask":["attacking","blocks"]}):
    cfg={**S.CFG,"arch":"tokens","width":64,"blocks":2,"tok":tok,"inputs":"ents","name":"x","iddrop":.3}
    torch.manual_seed(0); m=S.make(cfg,spec,torch.device('cpu')); rows=np.arange(0,512); r=torch.from_numpy(rows)
    t0=time.time(); z=m.z(g,rows,r,True); kl,ag=m.kl(g,rows,z,T); loss=kl.mean()+S.win_logit(m.net,z,"bce").pow(2).mean(); loss.backward()
    print(tok,'kl',kl.mean().item(),'t',round(time.time()-t0,2),'finite', all(torch.isfinite(q.grad).all() for q in m.parameters() if q.grad is not None))
    m.eval()
    with torch.no_grad():
        if tok.get("act"): m.p2.weight.normal_(0,.1)
        z1=m.z(g,np.arange(64),torch.arange(64),False); l1=m.logits(g,np.arange(64),z1)[0]
        k=np.array([40]); z2=m.z(g,k,torch.tensor(k),False); l2=m.logits(g,k,z2)[0]
        c=g.nlegal[40]; print('  batch independent: z',(z1[40]-z2[0]).abs().max().item(),'logits',(l1[40,:c]-l2[0,:c]).abs().max().item())
