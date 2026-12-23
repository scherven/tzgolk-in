"""build.py SRC OUTEXE [test]: compiles a copy of the crate's src with cargo's own rustc
commands (vv.log) against my target folder."""
import os, re, subprocess, sys
S='/private/tmp/claude-501/s/891920145250/scratchpad/w2check'; M='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg'
cmds=[l for l in re.sub(r'\x1b\[[0-9;]*m','',open(S+'/vv2.log').read()).split('\n') if 'Running `' in l and '--crate-name' in l]
lib=[l for l in cmds if '--crate-name mtg_aky' in l][-1]; bin_=[l for l in cmds if '--crate-name aky_play' in l][-1]
def cmd(l): return l.strip()[len('Running `'):].rstrip('`').replace(S+'/target/',S+'/frozen/')
def build(src,exe,slot='a'):
    out=f'{S}/out-{slot}'; os.makedirs(out,exist_ok=True)
    for l,f in ((lib,'lib.rs'),(bin_,'bin/aky-play.rs')):
        c=cmd(l).replace(' aky/src/'+f,f' {src}/{f}')
        assert src in c
        c=re.sub(r'--out-dir \S+','--out-dir '+out,c)
        c=re.sub(r'incremental=\S+','incremental='+out+'/inc',c); c=re.sub(r'--error-format=json --json=\S+','',c); c=c.replace('-Zthreads=8','-Zthreads=2'); c=re.sub(r'codegen-units=\d+','codegen-units=2',c)
        if 'bin/' in f: c=re.sub(r'--extern mtg_aky=\S*/(\S+)','--extern mtg_aky='+out+r'/\1',c)
        r=subprocess.run(['bash','-c',c],cwd=M,capture_output=True,text=True)
        if r.returncode: return r.stderr
        warn=r.stderr
    e=[f for f in os.listdir(out) if f.startswith('aky_play') and '.' not in f][0]
    os.replace(f'{out}/{e}',exe); return None
if __name__=='__main__':
    e=build(sys.argv[1],sys.argv[2])
    if e: print(e[-6000:]); sys.exit(1)
    print('built',sys.argv[2])
