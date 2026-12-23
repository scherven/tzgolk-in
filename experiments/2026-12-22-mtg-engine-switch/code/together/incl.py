import sys,re,collections
f=sys.argv[1]; pat=sys.argv[2:] 
rust=lambda s: re.sub(r'\d+','.',s)
def short(sym):
    m=re.findall(r'(\d+)([A-Za-z_][A-Za-z0-9_]*)',sym)
    out=[]
    # demangle v0 roughly: identifiers preceded by lengths
    i=0
    for m in re.finditer(r'(\d+)_?([A-Za-z_])',sym):
        n=int(m.group(1)); st=m.start(2)
        w=sym[st:st+n]
        if len(w)==n and n>2 and not re.match(r'^Cs|^Nt',w): out.append(w)
    return '::'.join(out[-3:]) if sym.startswith('_R') else sym
incl=collections.Counter(); selfc=collections.Counter(); stack=[]; tot=0; callers=collections.defaultdict(collections.Counter)
on=False
lines=open(f).read().split('\n')
rows=[]
for l in lines:
    if l.startswith('Total number in stack'): break
    m=re.match(r'^([ +!:|]*)(\d+) (.+?)  \(in ([^)]+)\)',l)
    if not m: continue
    rows.append((len(m.group(1)),int(m.group(2)),short(m.group(3))))
# find busy threads: rows under a thread; skip stacks that end in semaphore/wait
stack=[]
n=len(rows)
for k,(d,c,s) in enumerate(rows):
    while stack and stack[-1][0]>=d: stack.pop()
    kids=0; j=k+1
    # self = c - sum(children)
    dd=None
    while j<n and rows[j][0]>d:
        if dd is None: dd=rows[j][0]
        if rows[j][0]==dd: kids+=rows[j][1]
        j+=1
    selfc[s]+=c-kids
    if s not in [x[1] for x in stack]: incl[s]+=c
    if stack: callers[s][stack[-1][1]]+=c
    stack.append((d,s))
if pat:
    for p in pat:
        for s in incl:
            if p in s: print(incl[s],selfc[s],s,callers[s].most_common(4))
else:
    for s,c in incl.most_common(75): print(c,selfc[s],s[:140])
