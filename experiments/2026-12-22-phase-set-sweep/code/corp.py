"""corp.py REGEX: matching Oracle lines in the base data (name | match context | flagged?)"""
import json,re,sys
d=json.load(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/base/card-data.json'))
n=0
for c in d.values():
    for l in (c.get('oracle_text') or '').split('\n'):
        m=re.search(sys.argv[1],l,re.I)
        if m:
            n+=1
            if n<=int(sys.argv[2]) if len(sys.argv)>2 else 40: print(c['name'],'|',l[max(0,m.start()-60):m.end()+90])
print(n)
