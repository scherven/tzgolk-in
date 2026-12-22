# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/tables.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Card tables of many sets as sparse matrices (one call of the player per set)."""
import json, os, subprocess, sys, numpy as np, scipy.sparse as sp, random
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
from types import SimpleNamespace
from net_to_set import card_list
E='/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; R='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
cov=json.load(open(E+'coverage.json'))
ok=[c for c in cov if c['pack']>=0.92 and not c['empty'] and c['date']>='2003' and 150<=c['cards']<=420]
must=['FDN','DSK','KTK','M10','KHM','ISD','RTR','BLB','WOE','DOM','ZEN','M19']
codes=[c['code'] for c in ok if c['code'] not in must]; random.Random(0).shuffle(codes); codes=must+codes
a=SimpleNamespace(cache=E+'cache',names_bin=R+'target.nosync/release/mtg-17l',table_bin=R+'data.nosync/heur-lab/bin/mtg-play7')
lo,hi=int(sys.argv[1]),int(sys.argv[2])
for c in codes[lo:hi]:
    f=E+f'tables/{c}.npz'
    if os.path.exists(f): continue
    env={**os.environ,'MTG_FORMAT':'set:'+c}; g=E+f'tables/{c}.f32'
    subprocess.run([a.table_bin,'entities',g],env=env,capture_output=True,check=True)
    t=np.fromfile(g,dtype=np.float32).reshape(-1,5382)[1:-1]; os.remove(g); sp.save_npz(f,sp.csr_matrix(t))
print(len(codes),'sets to choose from; done',len(os.listdir(E+'tables')))
