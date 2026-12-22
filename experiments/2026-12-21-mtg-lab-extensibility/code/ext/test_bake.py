# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/test_bake.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
import sys, json, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools'); sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
torch.set_num_threads(2)
from pathlib import Path
from safetensors.torch import load_file
from distil import Student, bake
from model import Net
from shards import load_shard, Ragged
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(E+'spec-FDN.json')); T=np.fromfile(E+'ent-FDN.f32',dtype=np.float32).reshape(288,-1)
sd=load_file(R+'runs/bridge-play/nets/i01960.safetensors')
m=Student(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64); m.load_state_dict(sd,strict=False); m.set_entities(T)
with torch.no_grad():
    c=m.ent_ctx(torch.relu(m.ent1(m.table))[287]); m.stem.bias+=c; m.ent_ctx.weight.zero_(); m.ent_ctx.bias.zero_()
print('bake error (action vectors)',bake(m,T,spec,Path(E+'nets/c08-fdn-baked.safetensors'),note='c08 baked'))
b=load_shard(Path(R+'lab/sp-c08/c000/s00'),spec); r=np.arange(3000)
def lg(path):
    s=load_file(path); n=Net(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64,ent_hidden=s['ent1.weight'].shape[0]); n.load_state_dict(s,strict=False); n.set_entities(T)
    sp=Ragged(b['sp'],b['nsp']); L=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
    with torch.no_grad():
        v,rw,_,_=sp.take(r); z=n.trunk(torch.from_numpy(b['obs'][r]),(torch.from_numpy(v),torch.from_numpy(rw)))
        l,row,col,w=L.take(r); ids=torch.zeros(len(r),w,dtype=torch.long); mask=torch.zeros(len(r),w,dtype=torch.bool); ids[row,col]=torch.from_numpy(l); mask[row,col]=True
        return torch.log_softmax(n.policy_logits(z,ids,mask,(torch.from_numpy(b['afeat'][af.take(r)[0]]),torch.from_numpy(row),torch.from_numpy(col))),1),mask
a,mk=lg(R+'runs/bridge-play/nets/i01960.safetensors'); c,_=lg(E+'nets/c08-fdn-baked.safetensors')
print('largest log-prob difference over 3000 decisions',float((a-c)[mk].abs().max()))
