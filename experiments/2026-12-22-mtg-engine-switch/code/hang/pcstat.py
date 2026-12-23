import sys,json
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/tools')
import trainctl as t
cfg=t.load_cfg(); n=t.Node(cfg)
s=t.call(n.peer_url('pc'),'status',{'fresh':1},n.cfg['token'])
for r in s['runs']:
    if r['run'].startswith('fq') or r['running']: print(r['run'],r['running'],r['iter'],r['iters'],r['updated'],r['sec_per_iter'],r['eta_s'])
j=s.get('jobs')
print(json.dumps([x for x in (j or []) if 'fq' in json.dumps(x)])[:1500])
for r in s['runs']:
    if r['run'] in ('fq-l1','fq-lab'): print(json.dumps(r)[:1500])
print({k:v for k,v in s.items() if k not in ('runs','code')}.__str__()[:1500])
