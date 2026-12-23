import sys
W='/private/tmp/claude-501/s/891920145250/scratchpad/w2'
mode=sys.argv[1]
exec(open(W+'/mutants.py').read().split("if sys.argv[1]=='build'")[0])
KEEP=['exile_slot','tokens_deduced'] if mode=='run' else ['exile_slot','tokens_deduced','no_pinned','unblocked_last','order_key']
if mode=='build':
    for n,*e in MUT:
        if n in KEEP: build(n,e)
else:
    for n in KEEP:
        out=''
        for seed in range(10000,14000,250):
            r=subprocess.run([W+'/enc.sh',f'{W}/mutant-{n}','check','encoder','--games','250','--seed',str(seed)],capture_output=True,text=True)
            out=r.stdout.split('\n')
            if r.returncode: break
        print(n,'exit',r.returncode,'after games',seed+250-10000,'|',' '.join(out[1:4])[:300],flush=True)
