"""big.py BIN: 12,000 new phase games in chunks of 500; a chunk already done is skipped."""
import os, subprocess, sys, time
S='/private/tmp/claude-501/s/891920145250/scratchpad/w2check'; B=sys.argv[1]
F='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/fdn-decks.jsonl'
D=S+'/dsk-decks.jsonl'
P=[]
def add(name,fmt,decks,seed,chunks,args): P.extend((name,fmt,decks,seed+500*k,args,k%2) for k in range(chunks))
add('fdn-human-plain','FDN',F,100000,6,['--bend','4'])
add('fdn-human-styles','FDN',F,110000,5,['--bend','2','--styles','1'])
add('fdn-any-styles','FDN',F,120000,5,['--bend','2','--styles','1','--any-deck','1'])
add('dsk-styles','DSK',D,130000,4,['--bend','2','--styles','1'])
add('dsk-any-styles','DSK',D,140000,2,['--bend','2','--styles','1','--any-deck','1'])
add('dsk-plain','DSK',D,150000,2,['--bend','4'])
# One chunk of each kind first, then the rest.
P.sort(key=lambda p:(p[3]%10000))
for name,fmt,decks,seed,args,co in P:
    out=f'{S}/big/{name}-{seed}{"-obs" if co else ""}.json'
    if os.path.exists(out): continue
    env=dict(os.environ); env.pop('MTG_COMBAT_OBS',None)
    if co: env['MTG_COMBAT_OBS']='1'
    t=time.time()
    with open(out+'.tmp','w') as f, open(out[:-5]+'.err','w') as e:
        r=subprocess.run([S+'/enc.sh',fmt,decks,B,'check','encoder','--games','500','--seed',str(seed),'--threads','3']+args,stdout=f,stderr=e,env=env)
    os.replace(out+'.tmp',out)
    print(name,seed,'exit',r.returncode,round(time.time()-t),'s',flush=True)
