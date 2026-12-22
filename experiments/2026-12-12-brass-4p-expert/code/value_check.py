# Source: brass/data.nosync/bench/value_check.py (never committed), written 2026-12-12 00:40 local (05:40Z) in
# session d34fba56 just before launching selfplay/train/expert.py. Pre-flight for 4p-expert: does adding the
# value/critic loss (vcoef 0.5 vs 0) to one gentle distill round change anything? Copied verbatim below.
import sys, json, subprocess, numpy as np, torch
from pathlib import Path
R=Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in"); sys.path.insert(0,str(R/"selfplay/train"))
from expert import *
B=str(R/"brass/ai/target/release/brass-sp"); spec=json.loads(subprocess.check_output([B,"spec"]))
D=R/"brass/data.nosync/bench/distill-probe64"
st=torch.load(R/"brass/data.nosync/inits/4p-b-i2603.state.pt",weights_only=False,map_location="cpu")
d=Data([load_iteration(D/f"c200-0{c}",spec) for c in (0,1)],spec,.9,"mps"); h=Data([load_iteration(D/"c200-09",spec)],spec,.9,"mps")
base=build(spec,st,"mps"); print("start",h.stats(base))
for vc in (0.0,0.5):
    m=build(spec,st,"mps"); torch.manual_seed(0)
    print(vc,train_round(m,base,d,3,1e-4,4096,vc,np.random.default_rng(0))); print("  held-out",h.stats(m),flush=True)
    f=D/f"vc{vc}.safetensors"; export(m,f)
    for n,foil in (("4p-a","league/4p-a-i2720"),("4p-b","4p-b-i2603")):
        e=json.loads(subprocess.check_output([B,"arena","--a",f"net:{f}","--b",f"net:{R}/brass/data.nosync/inits/{foil}.safetensors","--deals","4000","--players","4","--threads","12","--seed","31","--quiet"]))
        print("  vs",n,round(e["margin"],2),round(e["margin_ci95"],2),flush=True)
