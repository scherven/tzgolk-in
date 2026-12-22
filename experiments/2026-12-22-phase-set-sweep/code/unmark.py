"""unmark.py KEY...: delete the confirmed-misparse rows of these card keys and the
marker in their committed fixture entries. Run from the worktree root."""
import sys,re,json,glob
t='crates/phase-ast/data/confirmed-misparses.toml'
s=open(t).read()
for k in sys.argv[1:]:
    s,n=re.subn(r'(?m)^  \{ key = "%s",.*\n'%re.escape(k),'',s); print(k,'rows',n)
open(t,'w').write(s)
for f in glob.glob('crates/engine/tests/fixtures/integration_cards/*.jsonl'):
    L=open(f).read().split('\n'); ch=0
    for i,l in enumerate(L):
        if '"confirmed_misparse"' not in l: continue
        if json.loads(l)['key'] in sys.argv[1:]:
            m=re.sub(r',"confirmed_misparse":"[a-z_]+"','',l)
            m=re.sub(r'"confirmed_misparse":"[a-z_]+",?','',m); json.loads(m); L[i]=m; ch+=1
    if ch: open(f,'w').write('\n'.join(L)); print(f,ch)
