import glob,re,collections
d=collections.defaultdict(lambda: collections.defaultdict(list))
for f in glob.glob('tm.*'):
    _,b,k=f.split('.')
    t=open(f).read()
    for name,pat in (('ms/game',r'([\d.]+) ms a game \(median'),('look ms/game',r'([\d.]+) ms a game in all'),('copy us',r'copy ([\d.]+) us'),('deal us',r'new deal ([\d.]+) us'),('option us',r'one option looked at ([\d.]+) us')):
        for x in re.findall(pat,t): d[k+' '+name][b].append(float(x))
for k in sorted(d):
    r=d[k]; base=min(r['aky-time-base'])
    print(k,'; '.join(f"{b}: min {min(v):.3f} med {sorted(v)[len(v)//2]:.3f} ({100*(min(v)/base-1):+.1f}%)" for b,v in sorted(r.items())))
