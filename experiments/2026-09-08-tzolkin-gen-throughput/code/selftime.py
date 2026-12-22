# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a4ed4fe3d8833e5fe.jsonl
# line 159, 2026-09-08T04:17:34.923Z (UTC); written by heredoc to $SC/selftime.py
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
import re,collections,sys
p=sys.argv[1]
lines=open(p,errors='replace').read().split('\n')
try: start=lines.index('Call graph:')
except ValueError: start=0
parsed=[]
for l in lines[start:]:
    m=re.match(r'^(\s*)(?:[+!:| ]*)(\d+)\s+(.*?)\s+\(in ([^)]*)\)', l)
    if m:
        pre=l[:l.index(m.group(2))]
        parsed.append((len(pre),int(m.group(2)),m.group(3),m.group(4)))
self=collections.Counter()
for i,(d,c,name,binn) in enumerate(parsed):
    child=0; j=i+1; cd=None
    while j<len(parsed):
        d2,c2,n2,b2=parsed[j]
        if d2<=d: break
        if cd is None: cd=d2
        if d2==cd: child+=c2
        j+=1
    self[(name,binn)]+=c-child
tot=sum(c for d,c,n,b in parsed if d==min(x[0] for x in parsed)) if parsed else 0
print("root total:", tot)
def short(n):
    n=re.sub(r'::h[0-9a-f]{16}$','',n)
    return n.replace('$LT$','<').replace('$GT$','>').replace('$u20$',' ').replace('$u5b$','[').replace('$u5d$',']').replace('$u7b$','{').replace('$u7d$','}').replace('..','::')[:96]
for (name,binn),c in self.most_common(30):
    if c<=0: continue
    print(f"{c:7d} {100.0*c/max(tot,1):6.2f}%  {short(name)}")
