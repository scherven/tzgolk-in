"""mkbatch.py N COMMIT step... : write a build-and-test batch for the night queue (or run it directly).
steps: parser | i:<target>:<filters> | lib:<pkg>:<filters> | gen | ws"""
import sys,json,os
n,commit,steps=sys.argv[1],sys.argv[2],sys.argv[3:]
R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg'
S='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep'
B=R+'/phase-wt.nosync/ori-build'
o=[f'cd {B} && export CARGO_TARGET_DIR={R}/target.nosync CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=none CARGO_PROFILE_TOOL_DEBUG=none RUSTFLAGS=; rc=0;',
   f'git checkout -q --detach {commit} && git log --oneline -1 | cut -c1-100;']
def test(name,args,filt):
    log=f'{S}/b{n}-{name}.log'
    o.append(f'echo "=== {name}"; nice -n 15 cargo test -j 2 {args} -- --test-threads 4 {filt} > {log} 2>&1; r=$?; echo "rc_{name}=$r"; [ $r -ne 0 ] && rc=$r; grep -E "^test .*FAILED|^test result" {log} | head -40; grep -E -A7 "^error" {log} | cut -c1-300 | head -150; grep -A10 "^---- " {log} | cut -c1-1500 | head -120;')
for s in steps:
    p=s.split(':',2)
    if p[0]=='parser': 
        test('parser','-p phase-parser --lib','')
        o.append(f'if grep -q "overflowed its stack" {S}/b{n}-parser.log; then echo OVERFLOW;')
        test('parser2','-p phase-parser --lib','--skip distribute_cardinality')
        o.append('fi')
    elif p[0]=='i': test('i'+p[1],f'-p phase-engine --test integration_{p[1]}',p[2])
    elif p[0]=='lib': test('lib-'+p[1],f'-p {p[1]} --lib',p[2])
    elif p[0]=='t': test(p[2],f'-p {p[1]} --test {p[2]}','')
    elif p[0]=='gen':
        log=f'{S}/b{n}-gen.log'
        o.append(f'echo "=== GEN"; MTGJSON_SKIP_REFRESH=1 nice -n 15 ./scripts/gen-card-data.sh > {log} 2>&1; r=$?; echo "gen rc=$r"; [ $r -ne 0 ] && rc=$r; tail -5 {log}; mkdir -p {S}/b{n}; cp client/public/card-data.json client/public/coverage-data.json {S}/b{n}/; python3 {S}/gaps.py {S}/b{n} TRK FRA HOB MSH > {S}/gaps{n}.txt; grep "^##" {S}/gaps{n}.txt;')
    elif p[0]=='base':
        o.append('git checkout -q --detach 14c2535128;'); test('base','-p phase-parser --lib',p[1]); o.append(f'git checkout -q --detach {commit};')
    elif p[0]=='ws':
        log=f'{S}/b{n}-ws.log'
        o.append(f'echo "=== WS"; nice -n 15 cargo test -j 2 --workspace --no-fail-fast -- --test-threads 4 --skip game_state_stack_budget > {log} 2>&1; r=$?; echo "ws rc=$r"; grep -E "^test .*FAILED|^test result: FAILED|^error|overflow" {log} | cut -c1-300 | head -60;')
o.append('echo "DONE rc=$rc"; exit $rc')
cmd='\n'.join(o)
open(f'{S}/batch{n}.sh','w').write(cmd+'\n')
if '--no-queue' not in os.environ.get('MK',''):
    q=R+'/data.nosync/runs/night/queue/cpu/'
    t=q+f'.tmp-cardfix-{n}'
    json.dump({"name":f"cardfix-{n}","cmd":["bash","-c",cmd],"env":{"RUSTFLAGS":""},"timeout":10800 if 'ws' in steps else 5400},open(t,'w'))
    os.rename(t,q+f'306-cardfix-{n}.json')
