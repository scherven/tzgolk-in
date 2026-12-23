import sys
W='/private/tmp/claude-501/s/891920145250/scratchpad/w2'
exec(open(W+'/mutants.py').read().split("if sys.argv[1]=='build'")[0])
t=[l for l in re.sub(r'\x1b\[[0-9;]*m','',open(W+'/vvt.log').read()).split('\n') if 'Running `' in l and '--crate-name mtg_aky' in l and '--test' in l][-1]
d=W+'/mut'; out=d+'/tout'; os.makedirs(out,exist_ok=True)
for n,*e in [('none',)]+[m for m in MUT if m[0] in ('no_pinned','unblocked_last','order_key','dead_split')]:
    shutil.rmtree(d+'/src',ignore_errors=True); shutil.copytree(M+'/aky/src',d+'/src',copy_function=shutil.copy)
    if e:
        f,a,b=e; s=open(f'{d}/src/{f}').read(); assert s.count(a)==1; open(f'{d}/src/{f}','w').write(s.replace(a,b))
    c=cmd(t).replace('aky/src/lib.rs',d+'/src/lib.rs'); c=re.sub(r'--out-dir \S+','--out-dir '+out,c); c=re.sub(r'incremental=\S+','incremental='+d+'/tinc',c); c=re.sub(r'--error-format=json --json=\S+','',c)
    r=subprocess.run(['bash','-c',c],cwd=M,capture_output=True,text=True)
    if r.returncode: print(n,'BUILD FAILED',r.stderr[-800:]); continue
    exe=[f for f in os.listdir(out) if f.startswith('mtg_aky') and '.' not in f][0]
    r=subprocess.run([W+'/enc.sh',f'{out}/{exe}','--test-threads','1','steps::','answers::','from_phase::'],capture_output=True,text=True)
    print(n,'exit',r.returncode,[l for l in r.stdout.split('\n') if 'FAILED' in l][:4],flush=True)
