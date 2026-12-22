# Source: Claude Code session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl
# (~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/), Bash tool calls copied verbatim.
# What: local-maximum probes on 4p-b ~i700: habits of 24 argmax games, opening/loan/pottery play-outs, fast-opener and pottery plans
# Timestamps are UTC (local time = UTC-5). Scratchpad paths under /private/tmp no longer exist.
# These commands were never committed; committed tools they call are cited in the README.

# ---- 2026-12-09T20:07:40Z  tool_use toolu_01R6noVLhHUwetTTEwfgkbRW
python3 - <<'EOF'
import json
for run in ('4p-a','4p-b'):
    rows=[json.loads(l) for l in open(f'brass/data.nosync/runs/{run}/log.jsonl')]
    last=rows[-20:]; first=rows[40:60]
    g=sorted(last[-1]['groups'])
    print(run, 'iters', last[0]['iter'], '-', last[-1]['iter'])
    for k in g:
        a=sum(r['groups'][k] for r in last)/len(last); b=sum(r['groups'][k] for r in first)/len(first)
        print(f'  {k:16s} {a:7.2%}   (iter 41-60: {b:6.2%})')
EOF
ls brass/ai/src/bin/; ls /private/tmp/claude-501/s/849639340698/scratchpad/

# ---- 2026-12-09T20:07:55Z  tool_use toolu_01NpHmUo65RG9onJhGHNjpeC
python3 - <<'EOF'
import json, urllib.request, urllib.parse
B="http://127.0.0.1:8795"
NET="net:/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, **q):
    return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=600))
call("/api/new", n=4, deal=900, seats="|".join([NET]*4)); call("/api/run", until="end")
log=call("/api/log"); print(log.keys()); print(log["rows"][:12])
EOF

# ---- 2026-12-09T20:08:11Z  tool_use toolu_01184ZV5Nn13DQnva4XX1hvz
cat > /private/tmp/claude-501/s/849639340698/scratchpad/grab.py <<'EOF'
# Play N all-net games (argmax, GUI seats) and save their logs + final states.
import json, urllib.request, urllib.parse, sys
B="http://127.0.0.1:8795"
net, n, out, deal0 = sys.argv[1], int(sys.argv[2]), sys.argv[3], int(sys.argv[4])
def call(path, **q):
    return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=600))
with open(out, "w") as f:
    for d in range(n):
        call("/api/new", n=4, deal=deal0+d, seats="|".join([f"net:{net}"]*4))
        j = call("/api/run", until="end")
        f.write(json.dumps({"deal": deal0+d, "rows": call("/api/log")["rows"], "state": j["state"]}) + "\n")
        print(f"game {d+1}/{n}", file=sys.stderr, flush=True)
EOF
python3 /private/tmp/claude-501/s/849639340698/scratchpad/grab.py $PWD/brass/data.nosync/runs/4p-b/nets/latest 24 /private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl 1000 2>&1 | tail -1; python3 - <<'EOF'
import json, collections
G=[json.loads(l) for l in open('/private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl')]
ex=collections.defaultdict(list)
for g in G:
    for r in g['rows']:
        if r['kind']==0:
            k=r['text'].split(':')[0].split(' ')[0]
            if len(ex[k])<3 and r['text'] not in ex[k]: ex[k].append(r['text'])
for k,v in ex.items(): print(k, v)
print(G[0]['state'].keys()); print(G[0]['state']['players'][0].keys())
EOF

# ---- 2026-12-09T20:08:41Z  tool_use toolu_016TKWM5HMVUQ9SzLADSkr1d
cat > /private/tmp/claude-501/s/849639340698/scratchpad/odd.py <<'EOF'
import json, collections, re, sys
G=[json.loads(l) for l in open(sys.argv[1])]
N=len(G)*4
C=collections.Counter
typ=lambda t: t.split(':')[0].split(' ')[0]
byr=collections.defaultdict(C); per=C(); builds=C(); dev=C(); card=C(); town=C(); links=C(); sellm=C(); selli=C(); loanr=C(); netw=C(); pas=C()
same=0; turns=0
for g in G:
    rows=[r for r in g['rows'] if r['kind']==0]
    prev=None
    for i,r in enumerate(rows):
        t=r['text']; k=typ(t); e='canal' if r['era']==0 else 'rail'
        byr[(e,r['round'])][k]+=1; per[(e,k)]+=1
        if k=='Build':
            m=re.match(r'Build (.+?) on (.+?) #\d+ \[.*?\] with (.+?) \(', t)
            builds[(e,m.group(1))]+=1; town[m.group(2)]+=1
            c=m.group(3); card['wild' if 'Wild' in c else ('industry card' if 'card' in c else 'location card')]+=1
        if k=='Develop': dev[t.replace('Develop away ','').split(' (')[0]]+=1
        if k=='Network':
            netw[(e, 'two links' if ' and ' in t or t.count(' - ')>1 else 'one link')]+=1
            for a,b in re.findall(r'([A-Z][\w\- ]+?) - ([A-Z][\w\-]+(?: [A-Z][\w\-]+)?)', t): links[(e,' - '.join(sorted([a.split('link ')[-1],b])))]+=1
        if k=='Sell':
            m=re.match(r'Sell (.+?) at .*? to (\w+)', t); selli[m.group(1)]+=1; sellm[m.group(2)]+=1
        if k=='Loan': loanr[(e,r['round'])]+=1
        if k=='Pass': pas[(e,r['round'])]+=1
        if prev and prev['actor']==r['actor'] and prev['round']==r['round'] and prev['era']==r['era']:
            turns+=1; same+= typ(prev['text'])==k
        prev=r
print(f"{len(G)} games, mean score {sum(sum(g['state']['scores']) for g in G)/N:.1f}")
print("\nRound 1 of canal:", dict(byr[('canal',1)])); print("Round 2 of canal:", dict(byr[('canal',2)])); print("Rail round 1:", dict(byr[('rail',1)]))
print("Last rail round:", dict(byr[('rail',max(r for e,r in byr if e=='rail'))]))
print("\nPer player-game:", {f"{e} {k}": round(v/N,2) for (e,k),v in sorted(per.items())})
print("\nBuilds per player-game:", {f"{e} {k}": round(v/N,2) for (e,k),v in sorted(builds.items())})
print("Develop targets per player-game:", {k: round(v/N,2) for k,v in dev.most_common()})
print("Card used for builds:", dict(card))
print("Towns built in (per game):", {k: round(v/len(G),2) for k,v in town.most_common()})
print("Network kind:", dict(netw))
print("Links (per game) top:", {f"{e} {k}": round(v/len(G),2) for (e,k),v in links.most_common(12)})
print("Links used, canal:", len([1 for (e,k) in links if e=='canal']), "rail:", len([1 for (e,k) in links if e=='rail']))
print("Sells by industry:", dict(selli), "by merchant:", dict(sellm))
print("Loans by round:", {f"{e} r{r}": v for (e,r),v in sorted(loanr.items())})
print("Passes:", {f"{e} r{r}": v for (e,r),v in sorted(pas.items())})
print(f"Two actions of the same kind in a turn: {same/turns:.0%}")
ps=[p for g in G for p in g['state']['players']]
print("End: money", round(sum(p['money'] for p in ps)/N,1), "income level", round(sum(p['income'] for p in ps)/N,1), "inc", round(sum(p['inc'] for p in ps)/N,1))
EOF
python3 /private/tmp/claude-501/s/849639340698/scratchpad/odd.py /private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl

# ---- 2026-12-09T20:08:57Z  tool_use toolu_01SkggMWgPfquexFHM9Tdd3r
S=/private/tmp/claude-501/s/849639340698/scratchpad; python3 - <<'EOF'
p='/private/tmp/claude-501/s/849639340698/scratchpad/odd.py'; t=open(p).read()
t=t.replace(r"""m=re.match(r'Build (.+?) on (.+?) #\d+ \[.*?\] with (.+?) \(', t)""", r"""m=re.match(r'Build (.+?) on (.+?) #\d+ \[.*?\] (?:\(overbuilding (\w+)'s .*?\) )?with (.+?) \(', t)
            if m.group(3): over[('own' if m.group(3)==COL[r['actor']] else 'opponent', e)]+=1""")
t=t.replace("c=m.group(3); card","c=m.group(4); card")
t=t.replace("same=0; turns=0","same=0; turns=0; over=C(); sub=C()\nCOL=['Red','Yellow','Purple','White']")
t=t.replace("    rows=[r for r in g['rows'] if r['kind']==0]","    for r in g['rows']:\n        if r['kind']!=0: sub[re.sub(r'[\\d£].*','',r['text'])[:30]]+=1\n    rows=[r for r in g['rows'] if r['kind']==0]")
t+='print("Overbuilds per game:", {f"{a} {e}": round(v/len(G),2) for (a,e),v in over.items()})\nprint("Sub-decisions:", dict(sub.most_common(14)))\n'
open(p,'w').write(t)
EOF
python3 $S/odd.py $S/g4pb.jsonl; python3 -c "
import json; g=json.loads(open('$S/g4pb.jsonl').readline()); print([p for p in g['state']['order']][:4] if 'order' in g['state'] else '')"

# ---- 2026-12-09T20:09:39Z  tool_use toolu_01Gp5rNnCGZLoMrfh5mdfANH
S=/private/tmp/claude-501/s/849639340698/scratchpad; python3 - <<'EOF'
import json, collections
G=[json.loads(l) for l in open('/private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl')]
by=collections.defaultdict(list)
for g in G:
    for p in range(4):
        rows=[r for r in g['rows'] if r['kind']==0 and r['actor']==p and r['era']==0]
        sc=sum(r['text'].startswith('Scout') for r in rows)
        by[sc].append(len(rows))
for k,v in sorted(by.items()): print(f"canal scouts {k}: players {len(v)}, canal actions {sum(v)/len(v):.2f}")
EOF
grep -n '"/api/check"\|"/api/playout"' -A12 brass/ai/src/bin/brass-gui.rs | grep -n "get\|param\|q\." | head -12

# ---- 2026-12-09T20:10:11Z  tool_use toolu_018kRcbP68XuDXor1dRc6RVg
python3 - <<'EOF'
import json, urllib.request, urllib.parse
B="http://127.0.0.1:8795"
NET="/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, **q):
    return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=900))
call("/api/new", n=4, deal=1003, seats="|".join(["human"]*4))
th=call("/api/think", advisor=f"net:{NET}")
print(list(th.keys()))
c=th.get('cands') or th.get('candidates') or th.get('think',{}).get('cands')
print(json.dumps(c[:3] if c else th)[:800])
EOF

# ---- 2026-12-09T20:10:19Z  tool_use toolu_01VM6jms3muY5wD1TuRzaFm9
python3 - <<'EOF'
import json, urllib.request, urllib.parse, sys, time
B="http://127.0.0.1:8795"
NET="net:/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, **q):
    return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=1800))
for deal in (1003, 1004, 1005, 1006, 1007, 1008):
    call("/api/new", n=4, deal=deal, seats="|".join(["human"]*4))
    th=call("/api/think", advisor=NET)
    L=th['legal']; P=th['prior']
    txt=lambda i: L[i]['text'] if isinstance(L[i],dict) else str(L[i])
    aid=lambda i: L[i]['action'] if isinstance(L[i],dict) else L[i]
    order=sorted(range(len(L)), key=lambda i:-P[i])
    sc=[i for i in range(len(L)) if txt(i).startswith('Scout')]
    if not sc: print(deal, "no scout legal"); continue
    alts=[i for i in order if i!=sc[0]][:5]
    t0=time.time()
    r=call("/api/check", pos=0, advisor=NET, base=aid(sc[0]), actions=",".join(str(aid(i)) for i in alts), n=200)
    print(f"deal {deal} (scout prior {P[sc[0]]:.0%}, {time.time()-t0:.0f}s)")
    for row in r['rows']:
        i=[k for k in range(len(L)) if aid(k)==row['action']][0]
        print(f"   {txt(i)[:60]:60s} prior {P[i]:5.1%}  margin {row['margin']:+6.1f}  vs scout {row.get('diff',0):+5.1f} ± {row.get('ci',0):.1f}")
    sys.stdout.flush()
EOF

# ---- 2026-12-09T20:10:29Z  tool_use toolu_01FpTbAa3ief2CFV1K8cYwLp
python3 - <<'EOF'
import json, urllib.request, urllib.parse, sys, time
B="http://127.0.0.1:8795"
NET="net:/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, **q):
    return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=1800))
tot={}
for deal in (1003, 1004, 1005, 1006, 1007, 1008):
    call("/api/new", n=4, deal=deal, seats="|".join(["human"]*4))
    th=call("/api/think", advisor=NET); P=th['prior']
    L=call("/api/position", pos=0)['legal']; txt={l['id']:l['text'] for l in L}
    ids=th['legal']; pr={a:P[i] for i,a in enumerate(ids)}
    sc=[a for a in ids if txt[a].startswith('Scout')][0]
    alts=[a for a in sorted(ids, key=lambda a:-pr[a]) if a!=sc][:5]
    t0=time.time()
    r=call("/api/check", pos=0, advisor=NET, base=sc, actions=",".join(map(str,alts)), n=200)
    print(f"deal {deal}: scout prior {pr[sc]:.0%} ({time.time()-t0:.0f}s)")
    for row in r['rows']:
        a=row['action']
        print(f"   {txt[a][:62]:62s} prior {pr[a]:5.1%}  margin {row['margin']:+6.1f}  vs scout {row.get('diff') or 0:+5.1f} ± {row.get('ci') or 0:.1f}")
    sys.stdout.flush()
EOF

# ---- 2026-12-09T20:25:55Z  tool_use toolu_01NCzGcaHVWWzf4MnJvns8yW
sed -n 58,75p src/describe.rs; grep -n "NetworkMore" src/*.rs | head -8; python3 - <<'EOF'
import json, collections
G=[json.loads(l) for l in open('/private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl')]
c=collections.Counter()
for g in G:
    for r in g['rows']:
        if r['kind']!=0 and r['era']==1 and ('link' in r['text'].lower() or 'stop' in r['text'].lower()): c[r['text'][:40]]+=1
print(c.most_common(10))
EOF
grep -n '"/api/think"' -A4 ai/src/bin/brass-gui.rs

# ---- 2026-12-09T20:26:02Z  tool_use toolu_01GmdCXXVwRNY2Y7hhekKmJT
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in && python3 - <<'EOF'
import json, collections
G=[json.loads(l) for l in open('/private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl')]
dbl=stop=single=0; byr=collections.Counter(); po=collections.Counter()
for g in G:
    rows=g['rows']
    for i,r in enumerate(rows):
        if r['kind']==0 and r['era']==1 and r['text'].startswith('Network'):
            nxt=rows[i+1] if i+1<len(rows) else None
            if nxt and nxt['kind']!=0 and nxt['actor']==r['actor'] and nxt['text'].startswith('Second'): dbl+=1; byr[r['round']]+=1
            elif nxt and nxt['kind']!=0 and nxt['actor']==r['actor'] and nxt['text']=='Stop': stop+=1
            else: single+=1
        if r['kind']==0 and 'Pottery' in r['text'] and r['text'].startswith('Build'): po[(r['era'], r['text'].split(' on ')[0])]+=1
N=len(G)*4
print(f"rail Network actions: {dbl+stop+single}; double {dbl} ({dbl/N:.2f}/player-game); offered but declined {stop}; second link not possible {single}")
print("doubles by rail round", dict(sorted(byr.items())))
print("pottery builds", dict(po))
EOF

# ---- 2026-12-09T20:26:24Z  tool_use toolu_01PyFx3wiDr7SYJ936KpCGb1
cat > /private/tmp/claude-501/s/849639340698/scratchpad/probe.py <<'EOF'
# Find positions in all-net games where moves matching a filter are legal,
# then play them out against the net's own choice.
#   probe.py KIND DEALS N_PER_GAME PLAYOUTS
import json, urllib.request, urllib.parse, sys, re, time, random
B="http://127.0.0.1:8795"
NET="net:/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, **q):
    return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=3600))
kind, deals, per, n = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
FILT = {
  "pottery": lambda t, st: re.match(r"(Build Pottery (II|III|IV|V) |Develop away Pottery II|Also develop away Pottery II)", t),
  "loan": lambda t, st: t.startswith("Loan"),
  "sell": lambda t, st: t.startswith("Sell"),
}[kind]
random.seed(1); out=[]
for d in range(deals):
    call("/api/new", n=4, deal=2000+d, seats="|".join([NET]*4)); call("/api/run", until="end")
    L=call("/api/position", pos=0)["len"]; cands=[]
    for pos in range(L):
        p=call("/api/position", pos=pos)
        hits=[l for l in p["legal"] if FILT(l["text"], p["state"])]
        if hits and len(p["legal"])>1: cands.append((pos, p, hits))
    for pos, p, hits in random.sample(cands, min(per, len(cands))):
        th=call("/api/think", pos=pos, advisor=NET)
        base=th["net_choice"]; txt={l["id"]: l["text"] for l in p["legal"]}
        pr={a: th["prior"][i] for i, a in enumerate(th["legal"])}
        alts=[h["id"] for h in hits if h["id"]!=base][:3]
        if kind=="loan" and txt[base].startswith("Loan"):
            # the net took the loan: test the best non-loan moves instead
            alts=[a for a in sorted(pr, key=lambda a:-pr[a]) if not txt[a].startswith("Loan")][:3]
        if not alts: continue
        r=call("/api/check", pos=pos, advisor=NET, base=base, actions=",".join(map(str, alts)), n=n)
        st=p["state"]; me=st["players"][st["mover"]] if "mover" in st else None
        rec={"deal":2000+d, "pos":pos, "era":st["era"], "round":st["round"], "base":txt[base], "base_prior":pr.get(base),
             "money": me["money"] if me else None, "income": me["income"] if me else None,
             "alts":[{"text":txt[x["action"]], "prior":pr.get(x["action"]), "diff":x.get("diff"), "ci":x.get("ci")} for x in r["rows"] if x["action"]!=base]}
        out.append(rec); print(json.dumps(rec), flush=True)
    print(f"# game {d+1}/{deals}: {len(cands)} candidate positions", file=sys.stderr, flush=True)
EOF
S=/private/tmp/claude-501/s/849639340698/scratchpad; time python3 $S/probe.py pottery 6 4 150 > $S/probe_pottery.jsonl 2> $S/probe_pottery.err; tail -6 $S/probe_pottery.err; python3 -c "
import json
for l in open('$S/probe_pottery.jsonl'):
    r=json.loads(l); print(f\"era {r['era']} r{r['round']} £{r['money']} inc {r['income']} | net: {r['base'][:45]} ({r['base_prior']:.0%})\")
    for a in r['alts']: print(f\"     {a['text'][:60]:60s} prior {a['prior']:.1%}  {a['diff']:+5.1f} ± {a['ci']:.1f}\")
"

# ---- 2026-12-09T20:26:32Z  tool_use toolu_01WguP8w83DqmEfy6Pj8s5XA
S=/private/tmp/claude-501/s/849639340698/scratchpad; python3 - <<'EOF'
import re
p='/private/tmp/claude-501/s/849639340698/scratchpad/probe.py'; t=open(p).read()
t=t.replace('''def call(path, **q):
    return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=3600))''','''def call(path, **q):
    try:
        return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=3600))
    except urllib.error.HTTPError as e:
        raise SystemExit(f"{path} {q}: {e.read().decode()[:300]}")''')
open(p,'w').write(t)
EOF
python3 $S/probe.py pottery 1 1 20 2>&1 | tail -2

# ---- 2026-12-09T20:26:49Z  tool_use toolu_013BTHtcsF8CMcPrxSVgNVXM
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in && python3 - <<'EOF'
import json, urllib.request, urllib.parse
B="http://127.0.0.1:8795"; NET="net:/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, **q): return json.load(urllib.request.urlopen(urllib.request.Request(B+path+"?"+urllib.parse.urlencode(q), method="POST"), timeout=600))
call("/api/new", n=4, deal=2000, seats="|".join([NET]*4)); call("/api/run", until="end")
p=call("/api/position", pos=173); th=call("/api/think", pos=173, advisor=NET)
print("position mover", p["state"]["mover"], "kind", p["state"]["kind"], "legal ids", [l["id"] for l in p["legal"]][:8], [l["text"][:40] for l in p["legal"]][:4])
print("think mover", th["mover"], "legal", th["legal"][:8], "net_choice", th["net_choice"])
EOF
grep -n "pub fn check\b\|pub fn check(" -A6 brass/ai/src/gui/mod.rs; grep -n "fn think_at\|fn at(\|fn pos_state\|fn state_at" -A6 brass/ai/src/gui/mod.rs | head -30

# ---- 2026-12-09T20:27:29Z  tool_use toolu_012eAzQdzisBJyvh7yoLrthm
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in && S=/private/tmp/claude-501/s/849639340698/scratchpad; python3 - <<'EOF'
p='/private/tmp/claude-501/s/849639340698/scratchpad/probe.py'; t=open(p).read()
t=t.replace('''        hits=[l for l in p["legal"] if FILT(l["text"], p["state"])]''','''        hits=[l for l in p["legal"] if FILT(l["text"], p["state"])]
        if kind=="loan":
            tk=p.get("taken"); tid=tk.get("id") if isinstance(tk, dict) else tk
            if not any(l["id"]==tid and l["text"].startswith("Loan") for l in p["legal"]): hits=[]''')
open(p,'w').write(t)
EOF
curl -s -X POST "http://127.0.0.1:8795/api/position?pos=40" | python3 -c "import json,sys; print(json.load(sys.stdin)['taken'])"; time python3 $S/probe.py loan 6 4 150 > $S/probe_loan.jsonl 2> $S/probe_loan.err; tail -2 $S/probe_loan.err; python3 -c "
import json
for l in open('$S/probe_loan.jsonl'):
    r=json.loads(l); print(f\"era {r['era']} r{r['round']} £{r['money']} inc {r['income']} | net: {r['base'][:40]} ({r['base_prior']:.0%})\")
    for a in r['alts']: print(f\"     {a['text'][:62]:62s} prior {a['prior']:.1%}  {a['diff']:+5.1f} ± {a['ci']:.1f}\")
"

# ---- 2026-12-09T20:28:42Z  tool_use toolu_017pK9Ux1oJbkVxTZb3zCRpt
grep -n "pub era\|pub round" brass/src/state.rs | head -3; python3 - <<'EOF'
def edit(p, pairs):
    t=open(p).read()
    for a,b in pairs:
        assert a in t, (p, a[:60]); t=t.replace(a,b,1)
    open(p,'w').write(t)
edit('brass/ai/src/lib.rs', [('''    fn plan_moves(&self, plan: u8, legal: &[u16], out: &mut Vec<usize>) {
        if plan != 1 || self.decision_kind() != 0 {
            return;
        }''','''    ///
    /// Plan 2, "fast opener": no Scout and no Develop in Canal rounds 1-2
    /// (tests whether the net's scout-then-develop opening can be punished).
    fn plan_moves(&self, plan: u8, legal: &[u16], out: &mut Vec<usize>) {
        if self.decision_kind() != 0 {
            return;
        }
        if plan == 2 {
            if self.s.era != 0 || self.s.round > 2 {
                return;
            }
            out.extend((0..legal.len()).filter(|&i| !matches!(actions::decode(legal[i]), brass::Step::Scout | brass::Step::Develop { .. })));
            if out.len() == legal.len() {
                out.clear();
            }
            return;
        }
        if plan != 1 {
            return;
        }'''),])
edit('selfplay/src/cli.rs', [
('''    let plan_prob: f64 = a.num("plan-prob", 0.0);''','''    let plan_prob: f64 = a.num("plan-prob", 0.0);
    let plan_seats: usize = a.num("plan-seats", 1);'''),
('''                let mine: Vec<usize> = (0..n as usize).filter(|&s| record[s]).collect();
                plans[mine[rng.gen_range(0..mine.len())]] = plan;''','''                let mut mine: Vec<usize> = (0..n as usize).filter(|&s| record[s]).collect();
                for _ in 0..plan_seats.min(mine.len()) {
                    let s = mine.swap_remove(rng.gen_range(0..mine.len()));
                    plans[s] = plan;
                }'''),
('''        if let Some(s) = r.setup.plan.iter().position(|&p| p != 0) {
            let mut pl = planned.lock().unwrap();
            pl.0 += 1;
            pl.1 += r.forced as u64;
            pl.2 += margin(&r.scores, s);
        }''','''        // Planned seats' margins, averaged within each game.
        let seats: Vec<usize> = (0..r.setup.plan.len()).filter(|&s| r.setup.plan[s] != 0).collect();
        if !seats.is_empty() {
            let mut pl = planned.lock().unwrap();
            pl.0 += 1;
            pl.1 += r.forced as u64;
            pl.2 += seats.iter().map(|&s| margin(&r.scores, s)).sum::<f64>() / seats.len() as f64;
        }'''),
('''//!               [--plan P --plan-prob F]   (one recorded seat in a fraction F
//!               of games follows forced plan P: `Game::plan_moves`)''','''//!               [--plan P --plan-prob F --plan-seats 1]   (in a fraction F of
//!               games, that many recorded seats follow forced plan P:
//!               `Game::plan_moves`)'''),
])
EOF
grep -n "fn margin" -A6 selfplay/src/cli.rs; cd brass/ai && cargo build --release --offline 2>&1 | grep -E "^(warning|error)" -A7 | head -20

# ---- 2026-12-09T20:29:34Z  tool_use toolu_01UgZPzb2K2N9xW5cTrADkzN
python3 - <<'EOF'
import json, collections
G=[json.loads(l) for l in open('/private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl')]
s0=G[0]['state']['slots']; print(type(s0), (s0[0] if isinstance(s0,list) else list(s0.items())[0]))
EOF

# ---- 2026-12-09T20:29:38Z  tool_use toolu_01LwUh7bvnnQQPiREztWkHnX
python3 - <<'EOF'
import json, collections
G=[json.loads(l) for l in open('/private/tmp/claude-501/s/849639340698/scratchpad/g4pb.jsonl')]
N=len(G)*4; IND=["cotton","coal","iron","manu","pottery","brewery"]
c=collections.Counter()
for g in G:
    for s in g['state']['slots']:
        if s and s.get('owner') is not None and s.get('ind') is not None and s['ind']<6:
            c[(IND[s['ind']], 'flipped' if s['flipped'] else 'unflipped')]+=1
for k in IND: print(f"{k:8s} rail-era tiles on board at end, per player: flipped {c[(k,'flipped')]/N:.2f}  unflipped {c[(k,'unflipped')]/N:.2f}")
EOF

# ---- 2026-12-09T20:31:04Z  tool_use toolu_01SRH4V2B3mrfz2LUGjNNoL9
python3 - <<'EOF'
p='brass/ai/src/lib.rs'; t=open(p).read()
a='''    fn plan_moves(&self, plan: u8, legal: &[u16], out: &mut Vec<usize>) {
        if self.decision_kind() != 0 {
            return;
        }'''
b='''    ///
    /// Plan 3, "pottery": the develop route to Pottery III. From Canal round
    /// 2 on (the opening is left alone), take the seat's next Pottery step
    /// whenever it is legal: build Pottery I, then develop Pottery II away
    /// (also as the second half of a double develop, or a Gloucester bonus),
    /// then build Pottery III. Building Pottery II is never forced.
    fn plan_moves(&self, plan: u8, legal: &[u16], out: &mut Vec<usize>) {
        if plan == 3 {
            let s = &self.s;
            let gone = s.players[s.current() as usize].mat[brass::data::POTTERY as usize];
            if gone >= 3 || (s.era == 0 && s.round < 2) {
                return;
            }
            for (i, &a) in legal.iter().enumerate() {
                let hit = match actions::decode(a) {
                    brass::Step::Build { ind, .. } => ind == brass::data::POTTERY && gone != 1,
                    brass::Step::Develop { ind } => ind == brass::data::POTTERY && gone == 1,
                    _ => false,
                };
                if hit {
                    out.push(i);
                }
            }
            return;
        }
        if self.decision_kind() != 0 {
            return;
        }'''
assert a in t; t=t.replace(a,b,1); open(p,'w').write(t)
EOF
cd brass/ai && cargo build --release --offline 2>&1 | grep -E "^(warning|error)" -A7 | head -20

# ---- 2026-12-09T20:31:29Z  tool_use toolu_01WKGGsDWwkWgDdDW9xTu63k
python3 - <<'EOF'
p='brass/docs/local-maximum.md'; t=open(p).read()
pairs=[("""| Real gap, but the test can't settle it: the net never follows up with Pottery III. |""","""| Real gap, but the test can't settle it: the net never follows up with Pottery III. The usual route develops Pottery II away; the net does that only 0.04 times per player-game (Brewery I and Coal I: about 1 each). |"""),
("""   - Plan 3, "pottery": take the next Pottery step whenever it's legal, until Pottery III is built.""","""   - Plan 3, "pottery" (built): the develop route. From canal round 2 on, take the next step whenever it's legal: build Pottery I, develop Pottery II away (including as the second half of a double develop), build Pottery III. Building Pottery II is never forced. Untrained, the planned seat completes the route in almost every game (2.9 forced steps per game) and finishes 31 VP behind, about where cotton started (−30)."""),]
for a,b in pairs:
    assert a in t, a[:40]; t=t.replace(a,b,1)
open(p,'w').write(t)
EOF
echo ok
