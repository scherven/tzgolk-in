# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/loo.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Leave-one-card-out: how much of c08's per-card rows can be predicted from the cards' rules text?"""
import json, numpy as np
from safetensors.numpy import load_file
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/'
names=['']+json.load(open(E+'cache/names-set-FDN.json'))
T=np.fromfile(E+'ent-FDN.f32',dtype=np.float32).reshape(288,-1)[:287].astype(np.float64)
B={"Plains","Island","Swamp","Mountain","Forest"}
cards=np.array([i for i,n in enumerate(names) if i and n not in B])
idf=np.log((1+len(T))/(1+(T!=0).sum(0)))+0.1
X=np.sign(T)*np.sqrt(np.abs(T))*idf; X=X[cards]; X=X/np.linalg.norm(X,axis=1,keepdims=True); X=X-X.mean(0)
with np.errstate(all='ignore'): K=X@X.T
def loo(Y):
    Y=Y-Y.mean(0); n=len(K); best=None
    for lam in (0.03,0.1,0.3,1,3,10,30):
        with np.errstate(all='ignore'):
            H=K@np.linalg.inv(K+lam*np.eye(n)); P=H@Y
        h=np.diag(H)[:,None]; res=(Y-P)/(1-h)
        r2=1-(res**2).sum()/((Y*n/(n-1))**2).sum()
        if best is None or r2>best[0]: best=(r2,lam)
    return best
for nm,f in [('gae08','runs/bridge-play/nets/i00000'),('c08','runs/bridge-play/nets/i01960'),('drafter i03080','runs/bridge-draft/nets/i03080'),('pretrained picks','pretrain/fdn-pick/net')]:
    d=load_file(R+f+'.safetensors')
    if 'play' in f:
        sp=d['sparse.weight'].reshape(287,14,256); po=d['policy.weight'][64:].reshape(287,8,256)
        zs=['my hand','my bf creature','','','','opp','','','','my deck','','stack','','']
        print(nm,'zones LOO R2:',' '.join('%d:%.2f'%(s,loo(sp[cards,s].astype(float))[0]) for s in range(12)))
        print('   action kinds LOO R2:',' '.join('%d:%.2f'%(k,loo(po[cards,k].astype(float))[0]) for k in range(1,8)))
    else:
        sp=d['sparse.weight'].reshape(287,3,256); po=d['policy.weight'].reshape(287,256)
        print(nm,'pool/pack/seen LOO R2:',' '.join('%.2f'%loo(sp[cards,s].astype(float))[0] for s in range(3)),' pick rows: %.2f'%loo(po[cards].astype(float))[0], ' pick bias %.2f'%loo(d['policy.bias'][cards][:,None].astype(float))[0])
