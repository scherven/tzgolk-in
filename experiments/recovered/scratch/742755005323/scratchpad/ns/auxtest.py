import sys, time
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
import numpy as np, torch, net_study as S, net_study_aux as A
torch.set_num_threads(2)
spec=S.load_spec(); t=time.time()
g=S.Games(S.chunk_dirs(S.LAB/'sp-c08',0,1),spec,torch.device('cpu'),0,300,True); print('load',time.time()-t,g.n,g.ids.shape)
t=time.time(); f,n=A.future_targets(g); print('future',f.shape,time.time()-t)
t=time.time(); c=A.card_targets(g,287); print('cards',c.shape,time.time()-t,'asked',(c>=0).mean(), 'yes share by slot')
ids=g.ids.numpy(); 
for s in (0,1,2,5,6):
    m=(ids<4018)&(ids%14==s)&(c>=0); print(s, m.sum()/g.n, c[m].astype(float).mean())
# check by hand on one game: life now, next horizon, end
i=0; rows=np.flatnonzero(g.game==3)
print('turn',g.turn[rows][::12]); print('mover',g.mover[rows][::12]); print('life me/opp',g.life[rows][::12].tolist())
print('future life me 2t',(f[rows,0]*10-20)[::12].round(0)); print('opp 2t',(f[rows,5]*10-20)[::12].round(0)); print('end me',(f[rows,20]*10-20)[::12].round(0)); print('end opp',(f[rows,25]*10-20)[::12].round(0)); print('y',g.y[rows][::12]); print('len',n[rows][::12]*8)
v=np.random.default_rng(0).normal(size=g.n)*0
for lam in (1.0,0.9,0.0):
    td=A.td_targets(g,v,lam); print('lam',lam,'td first/last',td[rows][[0,1,-2,-1]], 'corr with y',np.corrcoef(td,g.y)[0,1])
td=A.td_targets(g,g.y*0.5,0.9); print('v=y/2 ->',td[rows][:3],td[rows][-3:], g.y[rows][:3], g.y[rows][-3:])
# parity of the fast trunk with Net.trunk
net=S.load_net(S.C08,spec,'cpu'); 
from shards import load_iteration, Ragged
b=load_iteration(S.LAB/'sp-c08/c000',spec); r=np.arange(500); v,rr,_,_=Ragged(b['sp'],b['nsp']).take(r)
with torch.no_grad():
    z1=net.trunk(torch.from_numpy(b['obs'][r]),(torch.from_numpy(v),torch.from_numpy(rr))); z2=S.trunk(net,g.obs[:500],g.ids[:500],'full')
print('trunk parity',(z1-z2).abs().max().item())
lp,p=S.policy_of(net,g); print('policy parity',np.abs(lp[g.legal.off[:-1]+g.act]-g.logp).max(),'c08 ev',S.ll_ev(p,g.y))
