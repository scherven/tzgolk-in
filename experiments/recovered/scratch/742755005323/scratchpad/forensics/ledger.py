import json, datetime as dt, re
R="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/"
T=lambda s: dt.datetime.fromisoformat(s)
dec=[json.loads(l) for l in open(R+"bridge/decisions.jsonl")]
# step ends per cycle
ends={}
for r in dec: ends.setdefault(r["cycle"],{})[r["step"]]=T(r["t"])
order=["train","pull","play","labels","decks","refit","draft","gate"]
print("cycle | step ends"); 
prev_end=None
rows=[]
for k in range(9):
    e=ends[k]
    if k==0:
        continue
    start = ends[k-1]["gate"] if k>1 else ends[0]["gate"]
    t={}
    if k==1:
        # pull/play on the mac 23:31-23:32, labels 23:32-23:53 (3 batches), paused, PC: train ends 03:48, decks 04:37
        t["train(play PPO)"]=None
    seq=[("train",e.get("train")),("play check",e.get("play")),("labels",e.get("decks")),("refit",e.get("refit")),("draft PPO",e.get("draft")),("gate",e.get("gate"))]
    if k==1: seq=[("labels",e["decks"]),("refit",e["refit"]),("draft PPO",e["draft"]),("gate",e["gate"])]; start=e["train"]
    row={}; p=start
    for n,x in seq: row[n]=(x-p).total_seconds()/3600; p=x
    row["cycle total"]=(e["gate"]-start).total_seconds()/3600; rows.append((k,row))
for k,row in rows: print(k,{a:round(b,2) for a,b in row.items()})
tot={}
for k,row in rows:
    for a,b in row.items(): tot[a]=tot.get(a,0)+b
print("sum cycles 1-8 (PC sequential)",{a:round(b,2) for a,b in tot.items()})
# label seconds from batch logs
lab={}
for k in range(9):
    lab[k]=sum(json.loads(l)["collect_s"] for l in open(R+f"bridge/steps/labels-c{k:02d}/log.jsonl"))/3600
print("label hours by cycle",{k:round(v,2) for k,v in lab.items()},"sum",round(sum(lab.values()),2))
# training runs: time inside iterations, by host and in blocks
for run in ("bridge-play","bridge-draft"):
    L=[json.loads(l) for l in open(R+run+"/log.jsonl")]
    c=sum(x["collect_s"] for x in L)/3600; u=sum(x["update_s"] for x in L)/3600
    print(run,"iterations",len(L),"collect h",round(c,2),"update h",round(u,2),"total",round(c+u,2),"hosts",{h:sum(x["host"]==h for x in L) for h in {x["host"] for x in L}})
    st=[(T(m.group(1)),int(m.group(2))) for m in (re.match(r"(\S+ \S+)\s+\[[#-]+\] (\d+)/",l) for l in open(R+run+"/ppo.log")) if m]
    # contiguous blocks (gap > 10 min starts a new one)
    blocks=[]; s0=st[0]; p=st[0]
    for x in st[1:]:
        if (x[0]-p[0]).total_seconds()>600: blocks.append((s0,p)); s0=x
        p=x
    blocks.append((s0,p))
    for a,b in blocks: print("   ",a[0],"i%d"%a[1],"->",b[0],"i%d"%b[1],"  %.2f h  %.1f s/it"%((b[0]-a[0]).total_seconds()/3600,(b[0]-a[0]).total_seconds()/max(1,b[1]-a[1])))
    print("   wall in blocks: %.2f h"%(sum((b[0]-a[0]).total_seconds() for a,b in blocks)/3600))
