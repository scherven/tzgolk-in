import re,sys,collections
c=collections.Counter(); d=[]
for f in sys.argv[1:]:
    t=open(f).read()
    d+= [l[:420] for l in t.split('cut short:\n')[0].split('\n') if l.strip() and 'running' not in l]
    for l in t.split('\n'):
        m=re.match(r'\s+(\d+) (DIFF.*|expl.*|cut short:.*|TROUB.*|stopped.*|complete .*|options at.*|lands.*|micro.*|effect .*|nothing true|wins true)$',l)
        if m: c[re.sub(r' \| .*','',m[2])]+=int(m[1])
print('\n'.join(d)); print(sum(v for k,v in c.items() if k.startswith('options at')),'options')
for k,v in sorted(c.items()):
    if not k.startswith('options at'): print(f'{v:8} {k}')
