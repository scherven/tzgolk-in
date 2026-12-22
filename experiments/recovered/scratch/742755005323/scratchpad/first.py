import sys,json,numpy as np
sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train")
from pathlib import Path
from shards import load_iteration
L=Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/sp-c08")
spec=json.loads((L/"spec.json").read_text()); print(spec["kind_names"])
b=load_iteration(L/"c000",spec)
off=np.concatenate([[0],np.cumsum(b["nsp"])])
g,mv=b["game"],b["mover"]
key=g*2+mv; _,first=np.unique(key,return_index=True)
print("games",b["n_games"],"first rows",len(first))
o=b["obs"]
print("kind of first",np.bincount(b["kind"][first],minlength=5)); print("turn",np.bincount(o[first,0])[:6]); print("phase",o[first,3:16].sum(0)); print("active",np.bincount(o[first,1])); 
sl=[np.bincount(b["sp"][off[i]:off[i+1]]%14,minlength=14) for i in first]; sl=np.array(sl); print("hand sizes",np.bincount(sl[:,0])); print("library",np.bincount(sl[:,11])); print("total deck",np.bincount(sl[:,[0,1,2,3,4,11]].sum(1)))
w=o[first,16:48]; print("waiting hash",w.sum(0))
# sequences of the first few decisions of 5 games
for G in range(4):
    r=np.flatnonzero(g==G)[:8]
    print([(int(mv[i]),int(b["kind"][i]),int(o[i,0]),int(o[i,1]),int(np.argmax(o[i,3:16])),int(np.argmax(o[i,16:48])),int((b["sp"][off[i]:off[i+1]]%14==0).sum())) for i in r])
