import re,sys
from collections import Counter
f=sys.argv[1]
body=open(f,errors='replace').read().split('Call graph:')[1].split('Total number')[0].splitlines()
nodes=[]
for l in body:
    m=re.match(r'^([ +!:|]*)(\d+) (.*)$',l)
    if m: nodes.append((len(m[1]),int(m[2]),re.sub(r'\s+\(in .*','',m[3])))
# inclusive per name, counted once per path, on the thread that plays
incl=Counter(); st=[]; total=0; best=None
th=[i for i,n in enumerate(nodes) if n[2].startswith('Thread_')]+[len(nodes)]
for a,b in zip(th,th[1:]):
    if any('to_move_inner' in n[2] for n in nodes[a:b]): seg=nodes[a:b]; total+=seg[0][1]
    else: continue
    st=[]
    for d,n,name in seg:
        while st and st[-1][0]>=d: st.pop()
        if name not in [x[1] for x in st]: incl[name]+=n
        st.append((d,name))
print(f,total)
for k,v in incl.most_common(int(sys.argv[2])): print(f'{v/total:.3f} {k[:150]}')
