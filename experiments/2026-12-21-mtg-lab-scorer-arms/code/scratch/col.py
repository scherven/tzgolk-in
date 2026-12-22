import json, collections, numpy as np
R="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/bridge2-scorer/deep/pools.jsonl"
rows=[json.loads(l) for l in open(R)]
cards=json.load(open("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/fdn-cards.json"))
C="WUBRG"
def two(deck):
    n=[0]*5; cr=0; mv=[]
    for c in deck:
        x=cards[c]
        if x["land"]: continue
        mv.append(x.get("mv",0)); cr+=bool(x["creature"])
        for k in range(5):
            if x["colors"]>>k&1: n[k]+=1
    o=sorted(range(5),key=lambda k:-n[k]); return "".join(C[k] for k in sorted(o[:2])), n, cr, np.mean(mv), sum(v>0 for v in n)
for pol in ("D1","D"):
    r=[x for x in rows if x["pol"]==pol]; t=[two(x["deck"]) for x in r]
    cnt=collections.Counter(x[0] for x in t); print(pol,len(r),"colour pairs",{k:round(v/len(r),3) for k,v in cnt.most_common()})
    per=np.array([x[1] for x in t]); print("  share of spells by colour",dict(zip(C,np.round(per.sum(0)/per.sum(),3))),"creatures %.1f avg mana value %.2f colours used %.2f"%(np.mean([x[2] for x in t]),np.mean([x[3] for x in t]),np.mean([x[4] for x in t])))
    sc=np.array([x["score"] for x in r]); 
    for k,v in cnt.most_common(6): m=np.array([x[0]==k for x in t]); print("   ",k,m.sum(),"S* %.3f"%sc[m].mean())
