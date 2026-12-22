# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/bake_parity.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
import sys, json, numpy as np, torch
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train'); torch.set_num_threads(2)
from pathlib import Path
from safetensors.torch import load_file
from model import Net
from shards import load_iteration, Ragged
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
spec=json.load(open(E+'spec-FDN.json')); T=np.fromfile(E+'ent-FDN.f32',dtype=np.float32).reshape(288,-1)
n=Net(spec,width=256,blocks=6,head=128,residual=False,critic_dense=64); n.load_state_dict(load_file(R+'runs/bridge-play/nets/i01960.safetensors'),strict=False); n.set_entities(T)
b=load_iteration(Path(E+'bake-test'),spec); r=np.arange(len(b['act']))
sp=Ragged(b['sp'],b['nsp']); L=Ragged(b['legal'].astype(np.int64),b['nlegal']); af=Ragged(np.arange(len(b['legal'])),b['nlegal'])
with torch.no_grad():
    v,rw,_,_=sp.take(r); z=n.trunk(torch.from_numpy(b['obs'][r]),(torch.from_numpy(v),torch.from_numpy(rw)))
    l,row,col,w=L.take(r); ids=torch.zeros(len(r),w,dtype=torch.long); mask=torch.zeros(len(r),w,dtype=torch.bool); ids[row,col]=torch.from_numpy(l); mask[row,col]=True
    lp=torch.log_softmax(n.policy_logits(z,ids,mask,(torch.from_numpy(b['afeat'][af.take(r)[0]]),torch.from_numpy(row),torch.from_numpy(col))),1).numpy()
print(len(r),'decisions played by the baked net in Rust; largest difference from the original c08 in PyTorch: %.6f'%np.abs(lp[r,b['act']]-b['logp']).max())
