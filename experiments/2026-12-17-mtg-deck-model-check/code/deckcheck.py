# Recovered verbatim from /private/tmp/claude-501/s/619014157578/scratchpad/deckcheck.py (via experiments/recovered/scratch) (uncommitted scratch); copied into this record 2026-12-21.
import json, numpy as np
from scipy import sparse
from scipy.stats import spearmanr
from sklearn.metrics import roc_auc_score
H='data.nosync/human/'
z=np.load(H+'fdn-deck-model.cache.npz',allow_pickle=True)
X=sparse.csr_matrix((z['d'],z['i'],z['p']),shape=tuple(z['shape'])); names=z['names'].tolist()
basics,ncol,ctrl,y,te=z['basics'],z['ncol'],z['ctrl'],z['y'],z['test']
M=json.load(open(H+'fdn-deck-model.json'))['model']
w=np.array([M['weights'].get(n,0) for n in names]); wl=M['weights']['#lands']
wc=np.array([M['colors'][str(k)] for k in range(6)])
cardpart=X@w; colpart=wc[np.minimum(ncol,5)]; s=cardpart+basics*wl+colpart
skill=ctrl[:,1]; miss=ctrl[:,2]>0
T=te
print('held-out games',T.sum())
print('AUC s',round(roc_auc_score(y[T],s[T]),4),' cards only',round(roc_auc_score(y[T],cardpart[T]),4),' colours only',round(roc_auc_score(y[T],colpart[T]),4),' skill only',round(roc_auc_score(y[T&~miss],skill[T&~miss]),4))
# calibration by decile of s (held-out)
q=np.quantile(s[T],np.linspace(0,1,11))
print('\ns decile -> held-out win rate (mean predicted sigma(s+b) not shown)')
for i in range(10):
    m=T&(s>=q[i])&(s<=q[i+1]); print(f'  d{i+1} s[{q[i]:+.2f},{q[i+1]:+.2f}] n={m.sum():6d} win={y[m].mean():.3f} skill={np.nanmean(np.where(miss,np.nan,skill)[m])+0.55:.3f}')
print('\nby #colours (held-out): n, share, win, mean skill, win within skill bucket 0.55-0.60')
sk=skill+0.55
for k in range(6):
    m=T&(ncol==k)
    if m.sum()==0: continue
    mb=m&~miss&(np.abs(sk-0.575)<0.03)
    print(f'  {k}c n={m.sum():6d} share={m.sum()/T.sum():.3f} win={y[m].mean():.3f} skill={np.nanmean(np.where(miss,np.nan,sk)[m]):.3f} win|skill~.575={y[mb].mean() if mb.sum() else float("nan"):.3f} (n={mb.sum()}) w_col={wc[k]:+.3f}')
# card weights vs 17L GIH WR
ref=json.load(open(H+'fdn-17l-reference.json'))['cards']
c=[n for n in names if n in ref and ref[n].get('gih_wr') and ref[n].get('gih_games',0)>=2000]
print('\ncard weight vs GIH WR spearman',round(spearmanr([M['weights'][n] for n in c],[ref[n]['gih_wr'] for n in c])[0],3),'n',len(c))
print('card weight vs 17L ATA spearman (lower ATA=better)',round(spearmanr([M['weights'][n] for n in c],[-ref[n]['ata'] for n in c])[0],3))
# scale: spread of card part vs colour bonus
print('\nheld-out s spread: sd(cards part)=%.3f  sd(s)=%.3f  mono-2c bonus=%.3f  one card weight sd=%.3f'%(cardpart[T].std(),s[T].std(),wc[1]-wc[2],np.std(w)))
# held-out calibration by #colours: predicted vs actual
pred=1/(1+np.exp(-(s + M['delta']*ctrl[:,0] + M['skill']*ctrl[:,1] + M['intercept'])))
print()
for k in range(1,5):
    m=T&(ncol==k); print(f'{k}c held-out actual {y[m].mean():.3f} predicted {pred[m].mean():.3f}  n={m.sum()}  cards-part {cardpart[m].mean():+.3f}')
