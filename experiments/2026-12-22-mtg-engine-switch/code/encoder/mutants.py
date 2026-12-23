"""Plants one error at a time in a copy of the crate and builds aky-play from it with
cargo's own rustc commands (vv.log). Then `run` plays games with each: the check must fail."""
import os, re, shutil, subprocess, sys
W='/private/tmp/claude-501/s/891920145250/scratchpad/w2'; M='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg'
E='encode.rs'
MUT=[
 ('dead_split',E,'x.1 >= s.1)','x.1 > s.1)'),
 ('no_before',E,'v.ask.before.and_then(creature)','None::<Id>.and_then(creature)'),
 ('toughness_less_damage',E,'signed(o.toughness, 1));\n                        }','signed(o.toughness - o.damage as i32, 1));\n                        }'),
 ('sick_count',E,'usize::from(o.sick));','usize::from(o.sick && o.tapped));'),
 ('mean_not_rounded',E,'(sum + known.len() / 2)','sum'),
 ('exile_slot',E,'if own { 4 } else { 8 }','if mine { 4 } else { 8 }'),
 ('tokens_deduced',E,' && !o.token {',' {'),
 ('top_of_stack',E,'v.stack.last()','v.stack.first()'),
 ('blocks_declared',E,'is_some_and(|c| c.blocks_declared)','is_some_and(|c| c.blocks_declared && c.attackers.len() < 2)'),
 ('double_ids',E,'.filter(|id| !ids.contains(id))',''),
 ('walkers_as_player',E,'at_player: a.at.is_none()','at_player: true'),
 ('incoming','heuristic.rs','life <= self.incoming','life < self.incoming'),
 ('kills_any','heuristic.rs','.all(|b| o.power','.any(|b| o.power'),
 ('order_key','answers.rs','|| has(b, b"order")',''),
 ('no_needs','steps.rs','needs: d.needs.iter().map(|(a, n)| (oid(*a), *n)).collect()','needs: Default::default()'),
 ('no_pinned','steps.rs','filter(|o| o.pinned)','filter(|_| false)'),
 ('unblocked_last','steps.rs','trample: 0 });\n    }\n    let slots','trample: split.power });\n    }\n    let slots'),
 ('hidden_mana',E,'out[2].saturating_add(f[0])','out[2].saturating_add(1)'),
]
cmds=[l for l in re.sub(r'\x1b\[[0-9;]*m','',open(W+'/vv.log').read()).split('\n') if 'Running `' in l and '--crate-name' in l]
lib=[l for l in cmds if '--crate-name mtg_aky' in l][-1]; bin_=[l for l in cmds if '--crate-name aky_play' in l][-1]
def cmd(l): return l.strip()[len('Running `'):].rstrip('`')
def build(name,edit=None):
    d=W+'/mut'; shutil.rmtree(d+'/src',ignore_errors=True); shutil.copytree(M+'/aky/src',d+'/src',copy_function=shutil.copy)
    if edit:
        f,a,b=edit; s=open(f'{d}/src/{f}').read(); assert s.count(a)==1,(name,s.count(a)); open(f'{d}/src/{f}','w').write(s.replace(a,b))
    out=d+'/out'; os.makedirs(out,exist_ok=True)
    for l,src in ((lib,'lib.rs'),(bin_,'bin/aky-play.rs')):
        c=cmd(l).replace('aky/src/'+src,f'{d}/src/{src}')
        old=re.search(r'--out-dir (\S+)',c).group(1); c=c.replace('--out-dir '+old,'--out-dir '+out)
        c=re.sub(r'incremental=\S+','incremental='+d+'/inc',c); c=re.sub(r'--error-format=json --json=\S+','',c); c=c.replace('-Zthreads=8','-Zthreads=4')
        if 'bin/' in src: c=re.sub(r'--extern mtg_aky=\S*/(\S+)','--extern mtg_aky='+out+r'/\1',c)
        r=subprocess.run(['bash','-c',c],cwd=M,capture_output=True,text=True)
        if r.returncode: print(name,'BUILD FAILED',chr(10).join(re.findall(r'error.*(?:\n.*){0,4}',r.stderr))[:1500]); return False
    exe=[f for f in os.listdir(out) if f.startswith('aky_play') and '.' not in f][0]
    shutil.move(f'{out}/{exe}',f'{W}/mutant-{name}'); print(name,'built',flush=True); return True
if sys.argv[1]=='build':
    if build('none'):
        for n,*e in MUT: build(n,e)
else:
    for n in ['none']+[m[0] for m in MUT]:
        exe=f'{W}/mutant-{n}'
        for games in (30,300):
            r=subprocess.run([W+'/enc.sh',exe,'check','encoder','--games',str(games),'--seed',str(60000+games)],capture_output=True,text=True)
            if r.returncode or n=='none': break
        out=r.stdout.split('\n'); print(n,'exit',r.returncode,'games',games,'|',' '.join(out[1:4])[:260],flush=True)
