"""Carry finished students to DSK and write the arena lists qs-NAME.json (400 deals each, same as the c08 arenas).
usage: bake_students.py NAME..."""
import json, subprocess, sys, os
E='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/ext/'; T='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/'
base={s['name']:s for s in json.load(open(E+'q0.json'))}
for n in sys.argv[1:]:
    d=E+f'st-{n}/'
    assert os.path.exists(d+'result.json'),n
    out=E+f'nets/st-{n}-dsk.safetensors'
    if n.startswith('keep'): c=[sys.executable,T+'net_to_set.py','--net',d+'net.safetensors','--to','set:DSK','--fill','mean','--out',out,'--cache',E+'cache']
    else: c=[sys.executable,T+'distil.py','bake','--student',d+'student.pt','--from','set:FDN','--to','set:DSK','--drop-rows','--out',out,'--cache',E+'cache']
    r=subprocess.run(c,capture_output=True,text=True); print(n,r.stdout.strip()[-300:] or r.stderr[-600:])
    r.check_returncode()
    l=[dict(base['fdn-c08'],name=f'fdn-st-{n}',a='net:'+d+'net.safetensors'),dict(base['dsk-c08-mean'],name=f'dsk-st-{n}',a='net:'+out)]
    json.dump(l,open(E+f'qs-{n}.json','w'),indent=1)
