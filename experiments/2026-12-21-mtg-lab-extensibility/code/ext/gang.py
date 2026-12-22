# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/gang.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Second blockers in the new stepwise combat: how the heuristic scores them, what the group does, and how often a net adds one.
Bytes per option (combat.rs, facts, at 72+): 0-2 blocker X, 3-5 attacker A, 7 A can kill X, 8 A dies to its blockers, 9 A dies to X alone,
10 blockers already on A, 11 blockers A still needs, 23 staying out."""
import json, sys, numpy as np
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train')
from pathlib import Path
from shards import load_iteration
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
spec=json.load(open(E+'steps/spec.json'))
def ci(v,g):
    u,i=np.unique(g,return_inverse=True); s=np.bincount(i,v); c=np.bincount(i); m=v.mean(); e=s-m*c; return '%.3f ±%.3f (n=%d)'%(m,1.96*np.sqrt((e**2).sum())/len(v),len(v))
for net in sys.argv[1:]:
    b=load_iteration(Path(E+'steps/'+net),spec); n=len(b['act']); dec=np.repeat(np.arange(n),b['nlegal']); start=np.concatenate([[0],np.cumsum(b['nlegal'])[:-1]])
    f=b['afeat'].astype(int); F=f[:,72:]; blk=b['kind'][dec]==2; h=f[:,66]/4-8
    print('=====',net,{k:v.shape for k,v in b.items() if k in('obs','afeat')},'games',150)
    took=np.zeros(len(f),bool); took[start+b['act']]=True
    game=b['game'][dec] if 'game' in b else dec
    opt=blk&(F[:,23]==0)&(F[:,3]>0)
    first,second=opt&(F[:,10]==0),opt&(F[:,10]>=1)
    good=second&(F[:,8]==1)&(F[:,9]==0)
    print('block steps %d per 100 games %.0f'%((b['kind']==2).sum(),(b['kind']==2).sum()/1.5))
    for nm,s in (('first blocker on an attacker',first),('  scored below 0',first&(h<0)),('  A dies to X alone',first&(F[:,9]==1)),('second or later blocker',second),('  scored below 0',second&(h<0)),('  A dies only to the group',good),('  A dies only to the group, scored below 0',good&(h<0)),('  A dies only to the group, X survives',good&(F[:,7]==0)),('  A dies only to the group, X survives, scored below 0',good&(F[:,7]==0)&(h<0)),('  A lives anyway',second&(F[:,8]==0))):
        if s.sum(): print('%-55s per 100 games %6.0f  taken %s  mean score %.2f, below 0: %.2f'%(nm,s.sum()/1.5,ci(took[s].astype(float),dec[s]),h[s].mean(),(h[s]<0).mean()))
