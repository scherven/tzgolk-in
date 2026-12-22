import json,sys,difflib
a=json.load(open(sys.argv[1])); b=json.load(open(sys.argv[2]))
keys=['abilities','triggers','static_abilities','replacements','casting_options']
def strip(x):
    if isinstance(x,dict):
        return {k:strip(v) for k,v in x.items() if v not in (None,False,[],{}) and k not in ('description','target_prompt')}
    if isinstance(x,list): return [strip(v) for v in x]
    return x
for n in sys.argv[3:]:
    print('=====',n)
    for x in keys:
        sa=json.dumps(strip(a[n].get(x)),sort_keys=True,indent=0).splitlines()
        sb=json.dumps(strip(b[n].get(x)),sort_keys=True,indent=0).splitlines()
        if sa!=sb:
            for l in difflib.unified_diff(sa,sb,lineterm='',n=1):
                if l.startswith(('+','-')) and not l.startswith(('+++','---')): print(' ',x,l[:200])
