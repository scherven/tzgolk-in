import sys, shutil, time
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch, net_study as S, net_study_tokens as K
torch.set_num_threads(2)
d=Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/fake/c000')
if not d.exists():
    d.mkdir(parents=True); shutil.copytree(S.LAB/'sp-c08/c000/s00',d/'s00'); shutil.copytree(S.LAB/'sp-c08/c000/s01',d/'s01'); (d/'done').write_text('')
    rng=np.random.default_rng(0)
    for s in ('s00','s01'):
        N=len(np.fromfile(d/s/'act.u16',np.uint16)); nl=np.fromfile(d/s/'nlegal.u16',np.uint16).sum()
        n=rng.integers(5,40,N).astype(np.uint16); M=int(n.sum())
        f=np.zeros((M,26),np.int8); f[:,0]=rng.integers(0,5,M); f[:,1]=rng.integers(0,2,M); f[:,5]=rng.integers(0,6,M); f[:,17]=np.where(rng.random(M)<.1,rng.integers(0,5,M),-1); f[:,18]=-1; f[:,19]=rng.integers(0,127,M)
        n.tofile(d/s/'tok.n.u16'); rng.integers(0,288,M).astype(np.uint16).tofile(d/s/'tok.id.u16'); f.tofile(d/s/'tok.f.i8'); rng.integers(-1,5,(nl,2)).astype(np.int8).tofile(d/s/'tok.act.i8')
spec=S.load_spec(); g=S.Games([d],spec,torch.device('cpu'),0,120,True); print(g.n, len(g.games))
tn=S.load_net(S.C08,spec,'cpu'); lp,p=S.policy_of(tn,g); from shards import Ragged; T=Ragged(lp,g.nlegal.astype(np.int64))
for tok in ({}, {"kind":"pool"}, {"act":1,"ids":1,"bags":"all"}, {"dense":0,"mask":["attacking","blocks"]}):
    cfg={**S.CFG,"arch":"tokens","width":64,"blocks":2,"tok":tok,"inputs":"ents","name":"x","iddrop":.3}
    torch.manual_seed(0); m=S.make(cfg,spec,torch.device('cpu')); rows=np.arange(0,512); r=torch.from_numpy(rows)
    t=time.time(); z=m.z(g,rows,r,True); kl,ag=m.kl(g,rows,z,T); loss=kl.mean()+S.win_logit(m.net,z,"bce").pow(2).mean(); loss.backward()
    print(tok, 'z',tuple(z.shape),'kl',kl.mean().item(),'t',round(time.time()-t,2),'params',sum(p.numel() for p in m.parameters() if p.grad is not None), 'finite', all(torch.isfinite(p.grad).all() for p in m.parameters() if p.grad is not None))
    # order invariance: predictions don't depend on batch padding
    m.eval()
    with torch.no_grad():
        a=m.z(g,np.array([3]),torch.tensor([3]),False); b=m.z(g,np.arange(64),torch.arange(64),False)[3:4]; print('  padding changes z by',(a-b).abs().max().item())
    o=m.order(g,np.random.default_rng(0).permutation(g.n),256,np.random.default_rng(1)); print('  order ok',len(np.unique(o))==g.n)
    pr=S.predict(m,{**cfg,"task":"joint"},g,teacher=T); print('  predict',pr['p'].shape,pr['kl'].mean())
