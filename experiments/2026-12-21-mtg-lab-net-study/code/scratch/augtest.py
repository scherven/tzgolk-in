import sys
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from pathlib import Path
import numpy as np, torch, net_study as S
torch.set_num_threads(2)
d=Path('/private/tmp/claude-501/s/742755005323/scratchpad/ns/real/c000')
spec=S.load_spec(); g=S.Games([d],spec,torch.device('cpu'),0,120,True)
r=torch.arange(1000); m=S.Mixed(g,r,0.5,spec['n_sparse'])
same=(m.obs==g.obs[r]).all(1); n0=(g.ids[r]<spec['n_sparse']).sum(1); n1=(m.ids<spec['n_sparse']).sum(1)
print('rows with untouched obs',same.float().mean().item(),'ids mean before/after',n0.float().mean().item(),n1.float().mean().item(), 'untouched ids', ((n0==n1)&same).float().mean().item())
net=S.load_net(S.C08,spec,'cpu'); rows=np.arange(1000)
ids,mask,act,_=g.actions(rows)
with torch.no_grad():
    a=torch.log_softmax(net.policy_logits(S.trunk(net,m.obs,m.ids,"full"),ids,mask,act),1); b=torch.log_softmax(net.policy_logits(S.trunk(net,g.obs[r],g.ids[r],"full"),ids,mask,act),1)
kl=(b.exp()*(b-a).masked_fill(~mask,0)).sum(1)
print('KL own state vs mixed: untouched',kl[same].mean().item(),'mixed',kl[~same].mean().item(), 'finite',torch.isfinite(kl).all().item())
