import json,sys
d=json.load(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase.nosync/client/public/card-data.json'))
def strip(x):
    if isinstance(x,dict):
        return {k:strip(v) for k,v in x.items() if v not in (None,False,[],{}) and k not in ('description','target_prompt','sub_link','forward_result','optional_targeting','damage_kind','secondary','batched','trigger_zones','owner_library','enters_attacking','enter_tapped')}
    if isinstance(x,list): return [strip(v) for v in x]
    return x
for n in sys.argv[1:]:
    c=d[n.lower()]
    print('=====',n); print(c['oracle_text'])
    for k in ['abilities','triggers','static_abilities','replacements','casting_options']:
        if c.get(k): print(k, json.dumps(strip(c[k])))
