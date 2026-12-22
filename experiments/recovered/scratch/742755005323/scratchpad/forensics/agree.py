import sys, json, numpy as np, torch, time
sys.path.insert(0,"/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train")
import shards, model as M
from safetensors.torch import load_file
torch.set_num_threads(2)
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; R="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/bridge-draft/"
spec=json.load(open(R+"spec.json")); ent=np.fromfile(R+"entities.f32",np.float32).reshape(spec["entity"]["n_rows"],-1)
def batch(d):
    b=shards.load_iteration(__import__("pathlib").Path(d),spec); return b
def lg(net,b):
    n=len(b["act"]); L=int(b["nlegal"].max()); off=np.r_[0,np.cumsum(b["nlegal"])]
    row=np.repeat(np.arange(n),b["nlegal"]); col=np.arange(len(row))-off[row]; ids=np.zeros((n,L),np.int64); ids[row,col]=b["legal"]; mask=np.zeros((n,L),bool); mask[row,col]=True
    sr=np.repeat(np.arange(n),b["nsp"])
    with torch.no_grad():
        z=net.trunk(torch.tensor(b["obs"]),(torch.tensor(b["sp"]),torch.tensor(sr)))
        l=net.policy_logits(z,torch.tensor(ids),torch.tensor(mask),(torch.tensor(b["afeat"]),torch.tensor(row),torch.tensor(col)))
    return torch.log_softmax(l,1).numpy(),mask
its=[0,10,20,50,100,300,650,1060,1460,1860,2270,2670,3080,3480,3890]; out={}
for nm in ("final","pre"):
    b=batch(S+"dr-"+nm); P={}
    for i in its:
        net=M.Net(spec,256,6,128,True); sd=load_file(R+f"nets/i{i:05d}.safetensors"); mi=net.load_state_dict(sd,strict=False); assert not mi.unexpected_keys; net.set_entities(ent); net.eval(); P[i],mask=lg(net,b)
    if nm=="final": print("parity with Rust log-probs (i03080): max |diff|",np.abs(P[3080][np.arange(len(b["act"])),b["act"]]-b["logp"]).max())
    top={i:p.argmax(1) for i,p in P.items()}; print(f"\nstates from the {nm} drafter's own drafts (T=1): {len(b['act'])} picks; mean legal {b['nlegal'].mean():.1f}")
    kl=lambda p,q:(np.exp(p)*np.where(mask,p-q,0)).sum(1).mean(); en=lambda p:-(np.exp(p)*np.where(mask,p,0)).sum(1).mean()
    print("net     entropy  same pick as: previous listed | pretrained | i00650 | i03080    KL(prev||this)")
    for a,i in zip([None]+its[:-1],its):
        f=lambda j:(top[i]==top[j]).mean(); print(f"i{i:05d}  {en(P[i]):.3f}   "+("     -" if a is None else f"{f(a):6.3f}")+f"   {f(0):.3f}   {f(650):.3f}   {f(3080):.3f}    "+("" if a is None else f"{kl(P[a],P[i]):.3f}"))
    nl=b["nlegal"]
    for lo,hi in ((10,15),(5,9),(2,4)):
        m=(nl>=lo)&(nl<=hi); print(f"  picks with {lo}-{hi} different cards left ({m.sum()}): i00650 vs i01060 {(top[650]==top[1060])[m].mean():.3f}, i02670 vs i03080 {(top[2670]==top[3080])[m].mean():.3f}, pretrained vs i03080 {(top[0]==top[3080])[m].mean():.3f}")
    np.savez(S+f"agree-{nm}.npz",**{str(i):top[i] for i in its},nl=nl)
