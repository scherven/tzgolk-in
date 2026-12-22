# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/bench_lists.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""How does one training step's time grow with the card list? Real FDN decisions, ids spread over longer lists."""
import json, sys, time, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from pathlib import Path
from model import Net
from shards import load_shard, Ragged
torch.set_num_threads(2); DEV=sys.argv[1] if len(sys.argv)>1 else 'mps'
if DEV=='mps': torch.mps.set_per_process_memory_fraction(0.35)
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(E+'spec-FDN.json')); T=np.fromfile(E+'ent-FDN.f32',dtype=np.float32).reshape(288,-1)
b=load_shard(Path(R+'lab/sp-c08/c000/s00'),spec); B=4096; r=np.arange(B)
sp=Ragged(b['sp'],b['nsp']); L=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
v,rw,_,_=sp.take(r); l,row,col,w=L.take(r); f=b['afeat'][af.take(r)[0]]; rng=np.random.default_rng(0)
def sync():
    if DEV=='mps': torch.mps.synchronize()
class LegalOnly(Net):
    """policy_logits that scores only the legal actions"""
    def policy_logits(self,z,ids,mask,act=None):
        fe,rr,cc=act; aid=ids[rr,cc]; e=self.ent; enc=self._enc_cache
        q=(aid-e['action_offset'])//e['action_div']; ok=(aid>=e['action_offset'])&(q<e['n_rows'])
        a=self.act2(torch.relu(self.act1(fe.float()*self.act_scale)+self.ent_act(enc)[q.clamp(0,e['n_rows']-1)]*ok[:,None]))
        s=(z[rr]*self.policy.weight[aid]).sum(1)+self.policy.bias[aid]+(self.act_q(z)[rr]*a).sum(1)
        return torch.full(ids.shape,-1e9,device=z.device).index_put((rr,cc),s)
for sets,cards in ((1,287),(2,569),(4,1140),(8,2290),(16,4570),(28,8000)):
    s=json.loads(json.dumps(spec)); s['n_actions']=64+8*cards; s['n_sparse']=14*cards; s['entity']['n_rows']=cards+1; s['entity']['context_row']=cards
    k=rng.integers(0,sets,B); shift=lambda card,st: np.where(card==0,0,np.minimum(card+286*k[st],cards-1))    # each decision belongs to one set
    v2=shift(v//14,rw)*14+v%14; l2=np.where(l<64,l,64+8*shift((l-64)//8,row)+(l-64)%8)
    tab=np.concatenate([T[:1]]+[T[1:287]]*(cards//286+1))[:cards]; tab=np.concatenate([tab,T[-1:]])
    out=[]
    for cls in (Net,LegalOnly):
        torch.manual_seed(0); m=cls(s,width=256,blocks=6,head=128,residual=False,critic_dense=64); m.set_entities(tab); m.to(DEV); opt=torch.optim.Adam(m.parameters(),1e-4)
        o=torch.from_numpy(b['obs'][r]).to(DEV); S=(torch.from_numpy(v2).to(DEV),torch.from_numpy(rw).to(DEV)); F=(torch.from_numpy(f).to(DEV),torch.from_numpy(row).to(DEV),torch.from_numpy(col).to(DEV))
        ids=torch.zeros(B,w,dtype=torch.long); mask=torch.zeros(B,w,dtype=torch.bool); ids[row,col]=torch.from_numpy(l2); mask[row,col]=True; ids,mask=ids.to(DEV),mask.to(DEV); ts=[]
        for i in range(14):
            sync(); t=time.time(); z=m.trunk(o,S); lp=torch.log_softmax(m.policy_logits(z,ids,mask,F),1); loss=-lp[:,0].mean()+m.value2(torch.relu(m.value1(z))).pow(2).mean(); opt.zero_grad(set_to_none=True); loss.backward(); opt.step(); sync(); ts.append(time.time()-t)
        out.append((np.median(ts[4:])*1000,float(loss)))
        del m,opt; 
        if DEV=='mps': torch.mps.empty_cache()
    print('%2d sets, %4d cards: %.0f ms per step of %d decisions as it is; %.0f ms with logits for legal actions only (loss %.4f / %.4f)'%(sets,cards,out[0][0],B,out[1][0],out[0][1],out[1][1]),flush=True)
