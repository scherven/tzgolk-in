# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a0720a46bfcccd2f2.jsonl
# subagent 'Train on champion self-play (session 2, 2026-09-09 16:37-21:20 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T20:46:06.791Z Bash toolu_019GqKZqJGeEq14TcCpDUpAd
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/logs2/race.sh <<'EOF'
#!/bin/bash
# race.sh NAME CANDIDATE [BASELINE] [SIMS_HINT] [CONC] [GAMES]
# One writer per --out, always. Pinned binary only.
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
NAME=$1; CAND=$2; BASE=${3:-mcts:8192:heuristic:deeper}; CONC=${4:-8}; GAMES=${5:-1200}
OUT=$S/logs2/$NAME.jsonl
if pgrep -f "logs2/$NAME.jsonl" >/dev/null; then echo "ALREADY RUNNING: $NAME"; exit 1; fi
nohup nice -n 12 $S/bin3/arena --candidate "$CAND" --baseline "$BASE" \
  --mode solo --games $GAMES --concurrency $CONC --seed 4000000 \
  --out $OUT --resume --quiet > $S/logs2/$NAME.txt 2>&1 &
echo "$NAME pid $! -> $OUT"
EOF
chmod +x $S/logs2/race.sh
cat > $S/logs2/summ.py <<'EOF'
import json,sys,glob,os,math
for path in sorted(sum([glob.glob(p) for p in sys.argv[1:]],[])):
    rows=[]
    with open(path) as f:
        for line in f:
            line=line.strip()
            if not line: continue
            try: rows.append(json.loads(line))
            except Exception: pass
    if not rows: continue
    # de-dup by block seed if present
    seen={}
    for r in rows:
        k=r.get("seed", r.get("block", len(seen)))
        seen[k]=r
    rows=list(seen.values())
    keys=[k for k in ("centred","centered","mean_centred","cand_centred") if k in rows[0]]
    print(f"--- {os.path.basename(path)}  blocks={len(rows)}  dup_dropped={len(seen)!=0 and 0}")
    print("   fields:", ", ".join(sorted(rows[0].keys()))[:300])
EOF
echo ok; ls $S/logs2/
##### 2026-09-09T20:46:26.999Z Bash toolu_01Nk5oisZNnbcjQSKMmVsUrj
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/logs2/summ.py <<'PY'
"""Read-only block summariser for arena JSONL. Plays nothing, writes nothing."""
import json, sys, glob, os, math, statistics as st

def ci(xs):
    n=len(xs)
    if n<2: return (float('nan'),)*3
    m=sum(xs)/n; sd=st.stdev(xs); se=sd/math.sqrt(n)
    return m, m-1.96*se, m+1.96*se

for pat in sys.argv[1:]:
    for path in sorted(glob.glob(pat)):
        seen={}
        dup=0
        with open(path) as f:
            for line in f:
                line=line.strip()
                if not line: continue
                try: r=json.loads(line)
                except Exception: continue
                if r.get("seed") in seen: dup+=1
                seen[r["seed"]]=r
        rows=list(seen.values())
        if not rows:
            print(f"{os.path.basename(path):24s}  (empty)"); continue
        c=ci([r["centred"] for r in rows])
        v=ci([r["vs_base"] for r in rows])
        w=ci([r["win"] for r in rows])
        ab=sum(r.get("aborted",0) for r in rows)
        days=sum(r["days"] for r in rows)/len(rows)
        cand=sum(r["cand"] for r in rows)/len(rows)
        base=sum(r["base"] for r in rows)/len(rows)
        verdict = "STRONGER" if c[1]>0 else ("WEAKER" if c[2]<0 else "not distinguishable")
        print(f"{os.path.basename(path)[:-6]:26s} blk {len(rows):4d} dup {dup:3d} | "
              f"centred {c[0]:+7.3f} ({c[1]:+7.3f},{c[2]:+7.3f}) | "
              f"vs_base {v[0]:+7.3f} | win {w[0]:.3f} ({w[1]:.3f},{w[2]:.3f}) | "
              f"cand {cand:5.2f} base {base:5.2f} | days {days:.2f} ab {ab} | {verdict}")
PY
python3 $S/logs2/summ.py "$S/logs2/*.jsonl"; echo "blocks now: $(wc -l < $S/logs2/s2-control.jsonl)"; tail -2 $S/logs2/train-ch-scratch.log
