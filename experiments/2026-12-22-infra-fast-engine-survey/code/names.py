import json,re
S='/private/tmp/claude-501/s/891920145250/scratchpad/'
b=json.load(open(S+'compact/blocks.json')); k=open(S+'eng/anti_known.txt').read(); bl=open(S+'eng/anti_back.txt').read()
tree=open(S+'eng/anti.tree').read()
def slug(n): return re.sub(r'[^a-z0-9]+','-',n.lower().replace(',','')).strip('-')
sec=re.split(r'\n## ',k)
for s in b:
    names=[n for n in b[s]]
    hit={}
    for x in sec[1:]:
        h=[n for n in names if len(n)>5 and n in x]
        if h: hit[x.splitlines()[0]]=h
    miss=[n for n in names if '/'+slug(n)+'.card' not in tree and not re.search(r'/'+re.escape(slug(n))+r'[-.]',tree)]
    print(s,len(names),'no card file found:',len(miss),miss[:32]); print('   named in known issues:',hit)
print(len(re.findall(r'\.card\b',tree)),'card files')
