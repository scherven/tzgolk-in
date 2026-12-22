#!/usr/bin/env python3
import sys,glob,os
a=sys.argv[1:]; i=a.index('--'); t=a[i+1:]; f=[];sk=[];k=0
while k<len(t):
    if t[k]=='--skip': sk.append(t[k+1]);k+=2
    elif t[k]=='--test-threads': k+=2
    elif t[k].startswith('--'): k+=1
    else: f.append(t[k]);k+=1
which='tests/*' if '--workspace' in a else ('tests/parser' if '--lib' in a else 'tests/'+a[a.index('--test')+1])
bad=[]
for p in glob.glob(which):
    for l in open(p):
        n,r=l.split()
        if (f and not any(x in n for x in f)) or any(x in n for x in sk): continue
        ok=r=='ok' or (r=='loopy' and not os.path.exists('src/breaks_loop'))
        print(f'test {n} ... '+('ok' if ok else 'FAILED'))
        if not ok: bad.append((p,n))
for p,n in bad: print(f'\n---- {n} stdout ----\nassertion failed in {n}')
if bad: print('\nerror: 1 target failed:\n    `-p phase-engine --test '+os.path.basename(bad[0][0])+'`'); sys.exit(101)
