import json, numpy as np
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"; D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/"
z=np.load(S+"ata.npz"); names=[str(n) for n in z["names"]]; ok=z["ok"]; P,D0,D6=z["P"],z["D0"],z["D6"]
w=lambda p:np.array([json.load(open(D+p))["model"]["weights"].get(n,0.0) for n in names]); s0,s1,s9=w("bridge/s0.json"),w("bridge/s-c01.json"),w("bridge/s-current.json")
F=np.load(S+"compo.npz"); fr=dict(zip([str(x) for x in F["names"]],F["F"].T)); c=lambda a,b:round(float(np.corrcoef(a[ok],b[ok])[0,1]),3)
print("corr s0 vs s-c01",c(s0,s1),"| s0 vs s-current",c(s0,s9),"| s-c01 vs s-current",c(s1,s9))
print("did picks follow the scorer? corr of (pick earlier by) with (weight change): cycle-0 drafter -> final vs s0 -> s-current",c(D0-D6,s9-s0))
free=np.load(S+"weights.npz"); nm=json.load(open(S+"names.json")); ix=[nm.index(n) if n in nm else -1 for n in names]; late=np.array([free["PPO i1600-1800 (160k)"][i] if i>=0 else 0 for i in ix]); early=np.array([free["PPO i0-200 (160k)"][i] if i>=0 else 0 for i in ix])
print("independent check, corr with the free late-PPO card values: s0",c(s0,late),"s-c01",c(s1,late),"s-current",c(s9,late),"early PPO",c(early,late))
print("\ncard                      avg pick P -> c0 -> final     weight s0 / s-c01 / s-current / free late PPO    copies per deck (final)")
for i in np.argsort(-np.abs(D6-D0)*ok)[:14]: print(f"{names[i]:26s}{P[i]:5.1f} {D0[i]:5.1f} {D6[i]:5.1f}          {s0[i]:+.2f} {s1[i]:+.2f} {s9[i]:+.2f} {late[i]:+.2f}       {fr[names[i]][3]:.3f}")
