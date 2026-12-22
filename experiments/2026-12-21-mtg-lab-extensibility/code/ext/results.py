# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/results.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Print every finished result: arenas (with paired differences to a reference), rooms, students, readiness."""
import json, os, glob, numpy as np
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
def games(n):
    d={}
    for l in open(E+f'arena/{n}.games.jsonl'):
        r=json.loads(l); s=r['scores']; a=r['a_seat']; o=[x for i,x in enumerate(s) if i!=a]
        d.setdefault(r['deal'],{})[a]=1.0 if s[a]>max(o) else (0.5 if s[a]==max(o) else 0.0)
    return {k:np.mean(list(v.values())) for k,v in d.items() if len(v)==2}
def pair(a,b):
    x,y=games(a),games(b); k=sorted(set(x)&set(y)); d=np.array([x[i]-y[i] for i in k]); return d.mean(),1.96*d.std(ddof=1)/len(d)**.5,len(k)
R={os.path.basename(f)[:-5]:json.load(open(f)) for f in glob.glob(E+'arena/*.json')}
for n,r in sorted(R.items(),key=lambda t:(t[1]['spec']['format'],-t[1]['win'])): print('%-30s %.3f +-%.3f  %d games  %.1f/s'%(n,r['win'],r['win_ci95'],r['games'],r['games']/r['secs']))
print()
def cmp(a,b):
    if a in R and b in R and R[a]['spec']['decks']==R[b]['spec']['decks'] and R[a]['spec']['seed']==R[b]['spec']['seed']:
        m,c,k=pair(a,b); print('%-28s - %-24s %+.3f +-%.3f  (%d deals)'%(a,b,m,c,k))
for x in ('fdn-gae08','fdn-c08-forget-mean','fdn-c08-forget-zero','fdn-c08-forget-near','fdn-c08-notext','fdn-c08-blind'): cmp(x,'fdn-c08')
for x in ('dsk-c08-zero','dsk-c08-near','dsk-c08-random','dsk-c08-blind'): cmp(x,'dsk-c08-mean')
for x in ('fdn-c08-forget-mean',): cmp(x,'fdn-c08-blind')
cmp('ktk-c08-mean','ktk-c08-blind')
cmp('fdn-c08-noheur','fdn-c08'); cmp('dsk-c08-mean-noheur','dsk-c08-mean')
for f in ('fdn','dsk'): cmp(f'{f}-st-keep-noheur',f'{f}-st-keep')
for s in ('none','half','none-reg','none-norm','half-norm'):
    for f in ('fdn','dsk'): cmp(f'{f}-st-{s}',f'{f}-st-keep')
for s in ('none','half'):
    for f in ('fdn','dsk'): cmp(f'{f}-st-{s}-norm',f'{f}-st-{s}')
for f in ('fdn','dsk'): cmp(f'{f}-st-none-reg',f'{f}-st-none')
cmp('fdn-st-keep','fdn-c08'); cmp('dsk-st-keep','dsk-c08-mean')
print()
for f in sorted(glob.glob(E+'cells/*.json')):
    r=json.load(open(f)); print('%-26s %.3f +-%.3f  %d games %d rooms %s'%(os.path.basename(f)[:-5],r['win'],r['ci95'],r['games'],r['rooms'],r['ends']))
print()
for f in sorted(glob.glob(E+'st-*/result.json')):
    r=json.load(open(f)); h=r['rows_hidden']; s=r.get('rows_shown'); print('%-16s shown %s hidden same %.3f+-%.3f kl %.3f+-%.3f  active units %s, none %s'%(f.split('/')[-2],'same %.3f+-%.3f kl %.3f+-%.3f'%(s['same_choice'],s['same_ci'],s['kl'],s['kl_ci']) if s else '-'*38,h['same_choice'],h['same_ci'],h['kl'],h['kl_ci'],r.get('active_units_per_card'),r.get('cards_without_active_unit')))
print()
for f in sorted(glob.glob(E+'ready/*.json')):
    r=json.load(open(f)); print(os.path.basename(f)[:-5],{k:v for k,v in r.items() if k in ('games','banned','ends','unfinished','refusals_per_game','games_with_refusal','ms_per_game','ms_p99','choices_per_game','turns','unknown_named','face_down')})
