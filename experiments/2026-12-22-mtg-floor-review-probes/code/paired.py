"""Paired reading of the floor ablation: every variant plays the same seeds and decks,
so compare game by game. python3 paired.py DIR  (…/runs/floor-ablate/games)"""
import json,sys,statistics as st
from pathlib import Path
D=Path(sys.argv[1]); R={}
for f in sorted(D.glob('*.jsonl')):
    if not (D/(f.stem+'.done')).exists() and f.stem!='off-cancel': continue
    r={}
    for l in open(f,encoding='utf-8'):
        try: e=json.loads(l)
        except ValueError: continue
        g=e['matches'][0]['games'][0]; r[e['seed']]=(0.5 if g['winner'] is None else float(g['winner']==0))
    R[f.stem]=r
for v,r in R.items():
    print(f'{v:12s} n={len(r)} score {100*st.mean(r.values()):.2f}',end='')
    if v!='full':
        d=[r[s]-R['full'][s] for s in r if s in R['full']]
        se=100*st.stdev(d)/len(d)**.5
        print(f'  vs full {100*st.mean(d):+.2f} ± {se:.2f} (paired se), {sum(x!=0 for x in d)} results differ',end='')
    print()
