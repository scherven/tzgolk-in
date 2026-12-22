import json,sys
a=json.load(open(sys.argv[1])); b=json.load(open(sys.argv[2]))
keys=['abilities','triggers','static_abilities','replacements','casting_options','additional_cost','casting_restrictions']
ch=[]
for k in b:
    if k not in a: continue
    if any(json.dumps(a[k].get(x),sort_keys=True)!=json.dumps(b[k].get(x),sort_keys=True) for x in keys):
        ch.append(k)
print(len(ch))
for k in sorted(ch): print(' ',k)
