import json,sys,re
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
pub,s,rx=sys.argv[1:4]; rar=sys.argv[4] if len(sys.argv)>4 else 'cu'
pools=json.load(open(R+'data.nosync/draft-pools.json'))
d={c['name'].lower():c for c in json.load(open(pub+'/card-data.json')).values()}
flag={l.strip().lower() for l in open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/all0.txt')}
def st(o):
    if isinstance(o,dict):
        r={k:st(v) for k,v in o.items() if v not in(None,[],False,{}) and k not in('description','source_text','sub_link','declares_chosen_group','kind','trigger_zones','forward_result') and not(k=='damage_kind' and v=='Any') and not (k=='valid_card' and v=={'type':'SelfRef'})}
        t=r.pop('type',None); 
        if t=='Fixed' and set(r)=={'value'}: return r['value']
        if t=='Typed' : 
            tf=r.pop('type_filters',[]); return {'T':'/'.join(map(str,tf)),**r}
        if t is not None and not r: return t
        if t: return {t:r}
        return r
    if isinstance(o,list): return [st(x) for x in o]
    return o
seen=set();n=0
for sh,v in pools[s.lower()]['sheets'].items():
    for c in v['cards']:
        nm=c['name'] if isinstance(c,dict) else c; q=(c.get('rarity') if isinstance(c,dict) else '') or sh
        for f in nm.split(' // '):
            f=f.lower()
            if f in seen or f in flag or f not in d or q[0] not in rar: continue
            c2=d[f]; o=c2.get('oracle_text') or ''
            if not re.search(rx,o,re.I): continue
            seen.add(f);n+=1
            print('##',c2['name'],'|',re.sub(r'\([^)]*\)','',o).replace('\n',' // '))
            for k in('abilities','triggers','static_abilities','replacements'):
                for x in c2.get(k) or []: print(' ',k[0].upper(),re.sub(r'[" ]','',json.dumps(st(x))))
            m=[x for x in ('additional_cost','modal','casting_options','casting_restrictions') if c2.get(x)]
            if m: print('  +',re.sub(r'[" ]','',json.dumps({k:st(c2[k]) for k in m}))[:500])
print(n)
