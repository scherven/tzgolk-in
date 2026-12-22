import re,sys
D=sys.argv[0].rsplit('/',1)[0]
def rd(f):
    r={};cur=None
    for l in open(f):
        m=re.match(r'## (\w+) (\d+) pool',l)
        if m: cur=m[1]; r[cur]=[]; continue
        m=re.match(r'\[(\w+)\] (.*)',l)
        if m: r[cur].append((m[2].strip(),m[1]))
    return r
a,b=rd(D+'/gaps0.txt'),rd(D+'/'+sys.argv[1])
FA="Command the Stage|Lore, Pos|Spock, Always|Spider-Man, To|Mogis|Thada Adel|Face Yourself|Samut|Dr. Beverly|Last Light|Taskmaster|Massacre Girl|The Theorist|Leader, Super|Zero, Inc|World War Hulk|Storm, Force"
for s in a:
    now={n for n,_ in b[s]}; fa=[n for n,_ in a[s] if re.match(FA,n)]; cu=lambda l:sum(r in('common','uncommon') for _,r in l)
    fixed=[n for n,_ in a[s] if n not in now and n not in fa]
    print(s,'flagged',len(a[s]),'false',len(fa),'fixed',len(fixed),'left',len(now),'C/U left',cu(b[s]),'of',cu(a[s]),'new',now-{n for n,_ in a[s]})
    print('  FA',fa); print('  FIXED',fixed); print('  LEFT',[f'{n}({r[0]})' for n,r in b[s]])
