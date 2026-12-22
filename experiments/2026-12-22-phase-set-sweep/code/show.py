import json,sys
d=json.load(open(sys.argv[1]+'/card-data.json'))
DROP={'description','target_prompt','sub_link','forward_result','optional_targeting','damage_kind','batched','trigger_zones','owner_library','source_text','supported_formats'}
def strip(x):
    if isinstance(x,dict):
        r={k:strip(v) for k,v in x.items() if v not in (None,False,[],{}) and k not in DROP}
        if set(r)=={'type'}: return r['type']
        return r
    if isinstance(x,list): return [strip(v) for v in x]
    return x
def show(n,otext=True):
    c=d.get(n.lower())
    if not c: print('=====',n,'MISSING'); return
    print('=====',n); 
    if otext and "-t" in sys.argv: print(c['oracle_text'])
    for k in c:
        if k in('name','oracle_text','scryfall_oracle_id','color_identity','rulings','legalities','printings','mana_cost','card_type','power','toughness','rarities','oracle_id','flavor_name','related_token_ids','layout','supertypes','color_override','brawl_commander','metadata','is_commander','is_oathbreaker','edhrec_rank','salt','source_oracle_text','parse_warnings','non_ability_text','token_ids','loyalty'):continue
        if c.get(k): print(' *',k, json.dumps(strip(c[k])).replace('"',''))
if __name__=='__main__':
    for n in sys.argv[2:]: show(n)
