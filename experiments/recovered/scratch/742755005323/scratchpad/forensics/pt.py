import json
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/"; C=json.load(open(D+"data.nosync/human/fdn-cards.json"))
A=json.load(open(D+"phase.nosync/data/card-data.json")); print(type(A),len(A)); k=next(iter(A)); print(k,str(A[k])[:700])
ix={(v.get("name") or k).lower():v for k,v in A.items()} if isinstance(A,dict) else {v["name"].lower():v for v in A}
def num(x):
    if isinstance(x,dict): x=x.get("value",x.get("Fixed",x.get("fixed")))
    try: return int(x)
    except (TypeError,ValueError): return None
out={}
for n,c in C.items():
    v=ix.get(n.lower()) or ix.get(n.split(" // ")[0].lower())
    if v is None: print("missing",n); continue
    kw=v.get("keywords") or []; out[n]=dict(p=num(v.get("power")),t=num(v.get("toughness")),kw=[(k if isinstance(k,str) else next(iter(k))) for k in kw],mv=c["mv"],creature=c["creature"],land=c["land"],basic=c["basic"])
json.dump(out,open("/private/tmp/claude-501/s/742755005323/scratchpad/forensics/pt.json","w"))
cr=[n for n in out if out[n]["creature"]]; print(len(out),"cards",len(cr),"creatures; without a fixed body:",[n for n in cr if out[n]["p"] is None or out[n]["t"] is None][:20])
for n in ("Juggernaut","Llanowar Elves","Cackling Prowler","Crypt Feaster","Beast-Kin Ranger","Serra Angel"): print(n,out.get(n))
