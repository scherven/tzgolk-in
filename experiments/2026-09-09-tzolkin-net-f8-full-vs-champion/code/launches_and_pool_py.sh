# Recovered verbatim from session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a0720a46bfcccd2f2.jsonl
# subagent 'Train on champion self-play (session 2, 2026-09-09 16:37-21:20 EDT)'. Each '#####' line is one Bash tool call (UTC timestamp, tool id).
# $S / $SCRATCH = that session's scratchpad (wiped); $K = rs/data/net/ckpt (now rs/data.nosync/net/ckpt).

##### 2026-09-09T21:31:37.363Z Bash toolu_01J7cmyyaEq9Bery7jwMgmSM
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
pkill -f "logs2/smoke2-pri.jsonl"; sleep 1
pkill -f "logs2/p8-prior.jsonl"; sleep 2
echo "--- survivors ---"; ps aux | grep "[b]in3/arena" | grep -o "out [^ ]*" 
nohup $S/bin3/arena --candidate "mcts:8192:$S/ckpt3/p2000.safetensors@0.5:deeper,pri=eval" \
  --baseline "mcts:8192:heuristic:deeper" --mode solo --games 2000 --concurrency 10 --seed 8000000 --resume \
  --out $S/logs2/f8-full.jsonl --quiet > $S/logs2/f8-full.txt 2>&1 &
echo "f8-full $!"; sleep 5
ps aux | grep "[b]in3/arena" | awk '{print $2,$3"%",int($6/1024)"MB"}'; top -l 1 -n 0 2>/dev/null | grep -i PhysMem
##### 2026-09-09T21:32:12.229Z Bash toolu_01Sza45zEu8dr511XMemL7vU
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/logs2/PIDS <<EOF
selfplay(user's)  47343
train-ptr         99954   -> $S/ckpt3/gen0001
p2-prior  arena   2227    -> $S/logs2/p2-prior.jsonl
f8-full   arena   3829    -> $S/logs2/f8-full.jsonl
NOTE: never pkill -f on a jsonl path -- it matches the poll loops too (it did, twice).
      kill by PID from this file.
EOF
cat $S/logs2/PIDS
D=$S/logs2; until [ "$(cat ${D}/p2-prior.jsonl 2>/dev/null | wc -l | tr -d ' ')" -ge 10 ]; do sleep 90; done
date +%H:%M; python3 ${D}/summ.py "${D}/p2-prior.jsonl" "${D}/f8-full.jsonl"
##### 2026-09-09T22:44:11.646Z Bash toolu_019AwVEp9udPx8wWDN99aVSS
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
nohup $S/bin3/arena --candidate "mcts:8192:$S/ckpt3/p2000.safetensors@0.5:deeper,pri=eval" \
  --baseline "heuristic:full" --mode solo --games 2000 --concurrency 8 --seed 11000000 --resume \
  --out $S/logs2/l8-ladder.jsonl --quiet > $S/logs2/l8-ladder.txt 2>&1 &
echo "l8-ladder $! -> ladder anchor vs heuristic:full"
echo "l8-ladder arena   $! -> $S/logs2/l8-ladder.jsonl" >> $S/logs2/PIDS
cp $S/ckpt4/gen0001.pt $S/ckpt4/m8000.pt
OMP_NUM_THREADS=2 TZOLKIN_LIB=$S/bin3/libtzolkin.dylib nice -n 12 train/.venv/bin/python train/export.py --ckpt $S/ckpt4/m8000 --out $S/ckpt4/m8000.safetensors 2>&1 | head -1
SH=$S/champ-frozen/gen0020-003-20260909T202303Z.tzr
VALPROBE_FROM=0.90 VALPROBE_POLICY=1 nice -n 12 $S/bin3/valprobe $SH 12000 heuristic $S/ckpt4/m8000.safetensors "$S/ckpt4/m8000.safetensors@0.5" $S/ckpt3/p2000.safetensors 2>&1 | sed -e 's#/private/tmp/[^ ]*/ckpt[0-9]/##' | tail -30
##### 2026-09-09T23:31:46.145Z Bash toolu_011W3VVpoHPgSMg8dgGSAwmW
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
top -l 1 -n 0 2>/dev/null | grep -i PhysMem
nohup $S/bin3/arena --candidate "mcts:8192:$S/ckpt3/p2000.safetensors@0.5:deeper,pri=eval" \
  --baseline "mcts:8192:heuristic:deeper" --mode solo --games 800 --concurrency 6 --seed 8500000 --resume \
  --out $S/logs2/f8-full-b.jsonl --quiet > $S/logs2/f8-full-b.txt 2>&1 &
echo "f8-full-b $! (second independent seed range for the SAME race; pool by seed)"
echo "f8-full-b arena $! -> $S/logs2/f8-full-b.jsonl  (pool with f8-full.jsonl; disjoint seeds 8.5M vs 8.0M)" >> $S/logs2/PIDS
cat > $S/logs2/pool.py <<'PY'
"""Pool blocks across independent runs of the same race. Seeds are disjoint by construction."""
import json, sys, glob, math, statistics as st
rows = {}
for pat in sys.argv[1:]:
    for path in sorted(glob.glob(pat)):
        for line in open(path):
            line = line.strip()
            if not line: continue
            try: r = json.loads(line)
            except Exception: continue
            rows[r["seed"]] = r
rs = list(rows.values())
def ci(xs):
    n = len(xs); m = sum(xs)/n
    if n < 2: return m, float('nan'), float('nan')
    se = st.stdev(xs)/math.sqrt(n); return m, m-1.96*se, m+1.96*se
c = ci([r["centred"] for r in rs]); w = ci([r["win"] for r in rs]); v = ci([r["vs_base"] for r in rs])
print(f"POOLED  blocks {len(rs)}  games {sum(r['games'] for r in rs)}")
print(f"  centred  {c[0]:+8.3f}  ({c[1]:+7.3f}, {c[2]:+7.3f})")
print(f"  vs_base  {v[0]:+8.3f}")
print(f"  win        {w[0]:.3f}  ( {w[1]:.3f},  {w[2]:.3f})   null 0.250")
print(f"  cand {sum(r['cand'] for r in rs)/len(rs):.2f}  base {sum(r['base'] for r in rs)/len(rs):.2f}"
      f"  days {sum(r['days'] for r in rs)/len(rs):.2f}  aborted {sum(r.get('aborted',0) for r in rs)}")
PY
echo ok
