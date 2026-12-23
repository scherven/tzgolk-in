"""Errors in Decision::judged that no game shows (a forced play is made by the game itself): do the unit tests see them?"""
import subprocess,sys,re
T='/private/tmp/claude-501/s/891920145250/scratchpad/chkW1/tree/mtg/'
sys.path.insert(0,'/private/tmp/claude-501/s/891920145250/scratchpad/w2check'); src=open('/private/tmp/claude-501/s/891920145250/scratchpad/w2check/mut.py').read()
ns={}; exec("E,A,H,T,P,C='encode.rs','answers.rs','heuristic.rs','steps.rs','from_phase.rs','act.rs'\n"+src[src.index('MUT=['):src.index("F='/Users")],ns)
for n,f,a,b in ns['MUT']:
    if n not in sys.argv[1:]: continue
    p=T+'aky/src/'+f; was=open(p).read(); assert was.count(a)==1,n
    try:
        open(p,'w').write(was.replace(a,b))
        r=subprocess.run(['cargo','test','--release','-p','mtg-aky','--lib'],cwd=T,capture_output=True,text=True); t=r.stdout+r.stderr
        print(n,'| unit tests:','ok' if r.returncode==0 else 'DOES NOT BUILD' if 'could not compile' in t else 'CAUGHT by '+', '.join(sorted(set(re.findall(r'^    (\S+::\S+)$',t,re.M)))),flush=True)
    finally: open(p,'w').write(was)
