import re,sys,collections
# inclusive samples by function below explore_inner
L=open(sys.argv[1]).read().split('\n'); root=sys.argv[2]
i=next(k for k,l in enumerate(L) if l.startswith('Call graph'))
def dem(f):
    if not f.startswith('_R'): return f
    out=[];i=0
    while i<len(f):
        m=re.match(r'(?:s[0-9a-zA-Z]*_)?(\d+)_?',f[i:])
        if m and f[i].isdigit():
            n=int(m[1]);a=i+m.end();w=f[a:a+n]
            if len(w)==n and re.match(r'^[A-Za-z_]',w) and not re.match(r'^(Cs|Nt)',w): out.append(w); i=a+n; continue
        i+=1
    out=[w for w in out if w not in('core','alloc','std','play_p1','mtg_play')]
    return '::'.join(out[-3:]) if 'closure' not in f else '::'.join(out[-3:])
stack=[];inc=collections.Counter();selfc=collections.Counter();tot=0;tr=0
rows=[]
for l in L[i+1:]:
    m=re.match(r'^([\s+!:|]*)(\d+) (.*?)(?:  \(in|$)',l)
    if not m:
        if l.startswith('Total number'): break
        continue
    d=len(m[1]);n=int(m[2]);f=re.sub(r'::h[0-9a-f]{16}$','',m[3]); f=dem(m[3].strip())
    rows.append((d,n,f))
for k,(d,n,f) in enumerate(rows):
    while stack and stack[-1][0]>=d: stack.pop()
    names=[x[1] for x in stack]
    if k==0 or not stack: tot+=n
    inside=root=='' or any(root in x for x in names) or root in f
    if inside:
        if root in f and not any(root in x for x in names): tr+=n
        if f not in names: inc[f]+=n
        ch=0;j=k+1;cd=None
        while j<len(rows) and rows[j][0]>d:
            if cd is None or rows[j][0]<=cd: cd=rows[j][0]; ch+=rows[j][1]
            j+=1
        selfc[f]+=max(0,n-ch)
    stack.append((d,f))
print('all',tot,'in root',tr)
for f,n in inc.most_common(int(sys.argv[3])): print(f'{100*n/max(1,tr):5.1f}% {f[:130]}')
print('--self'); 
for f,n in selfc.most_common(22): print(f'{100*n/max(1,tr):5.1f}% {f[:130]}')
