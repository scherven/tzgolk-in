import sys, time
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch, net_study as S, net_study_tokens as K
torch.set_num_threads(2)
d=Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/real/c000')
spec=S.load_spec(); cpu=torch.device('cpu'); g=S.Games([d],spec,cpu,0,120,True)
st=S.Study(cpu); T=st.teacher(g)
rng=np.random.default_rng(0); rows=rng.choice(g.n,700,replace=False); r=torch.from_numpy(rows)
ids,mask,act,at=g.actions(rows,r)
f,row,col,L=g.legal.take(rows)
ok=np.array_equal(ids[act[1],act[2]].numpy(),f) and np.array_equal(act[1].numpy(),row) and np.array_equal(act[2].numpy(),col) and np.array_equal(act[0].numpy(),g.afeat.take(rows)[0]) and int(mask.sum())==len(f)
print('device gather equals host gather',ok, 'teacher', np.array_equal(T.on_dev[at].numpy(),T.take(rows)[0]))
# a net equal to c08 has KL 0 from the teacher
cfg={**S.CFG,"task":"distil","init":"c08","name":"x"}
m=S.make(cfg,spec,cpu).eval()
with torch.no_grad(): kl,ag=S.kl_of(*m.logits(g,rows,r,m.z(g,rows,r,False)),T)
print('KL of c08 itself',kl.abs().max().item(),'agree',ag.float().mean().item())
cfg={**S.CFG,"task":"distil","arch":"tokens","width":64,"blocks":2,"tok":{"act":1},"inputs":"ents","name":"x"}
torch.manual_seed(0); m=S.make(cfg,spec,cpu).eval()
with torch.no_grad():
    m.p2.weight.normal_(0,.1); m.net.act_q.weight.normal_(0,.1)
    z=m.z(g,rows,r,False); lg=m.logits(g,rows,r,z)[0]
    # by hand: the pair term of a few moves
    h,pad=m._tok; tk=K.load_tokens(g); raw=[np.fromfile(d/s/'tok.pair.i8',np.int8).reshape(-1,2) for s in ('s00','s01')]
    np_=np.concatenate([np.fromfile(d/s/'tok.npair.u8',np.uint8) for s in ('s00','s01')]).astype(int); raw=np.concatenate(raw); a2=np.concatenate([np.fromfile(d/s/'tok.act.i8',np.int8).reshape(-1,2) for s in ('s00','s01')])
    po=np.r_[0,np.cumsum(np_)]; base=m.net.policy_logits(z,ids,mask,act); err=0; nchk=0
    w=m.who.weight
    for b in rng.choice(700,60,replace=False):
        for c in range(g.nlegal[rows[b]]):
            j=g.legal.off[rows[b]]+c; ps=raw[po[j]:po[j+1]] if np_[j] else a2[[j]]
            v=lambda k,who: h[b,k] if k>=0 else w[who]
            u=sum(m.p2(torch.relu(m.p1(torch.cat([v(int(x),3), v(int(y),{-1:0,-2:1,-3:2}.get(int(y),0))])))) for x,y in ps)
            err=max(err,abs((lg[b,c]-base[b,c]-(m.net.act_q(z[b])*u).sum()).item())); nchk+=1
print('pair term by hand: max error',err,'over',nchk,'moves; pairs per move max',int(tk['pair_n'].max()))
for o in (dict(aug=0.5,arch='mlp',tok={}),):
    c={**S.CFG,"task":"distil","width":64,"blocks":1,"games":120,"epochs":2.0,"evals":1,"batch":1024,"lr":1e-3,"sched":"cos","name":"t",**o}
    st.cache={("train",120,0):g,"tune":g,"test":g}
    S.OUT=Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/out'); S.OUT.mkdir(exist_ok=True)
    t=time.time(); row=S.train(st,c,time.time()+1e3); print(o,{k:row[k] for k in('best_epoch','tune','test')},round(time.time()-t,1),'s')
c={**S.CFG,"task":"joint","arch":"tokens","width":64,"blocks":1,"games":120,"epochs":1.0,"evals":1,"batch":1024,"lr":1e-3,"name":"t2","tok":{"act":1,"d":32,"layers":1},"inputs":"ents","iddrop":.6,"save":1}
t=time.time(); row=S.train(st,c,time.time()+1e3); print({k:row[k] for k in('best_epoch','tune','test')},round(time.time()-t,1),'s')
cc,m=S.load_saved(st,"t2"); p=S.predict(m,{**cc,"task":"value"},g)["p"]; q=np.load(S.OUT/"preds/t2.npz")["p"]; print('saved net reproduces its predictions to',np.abs(p-q).max())
