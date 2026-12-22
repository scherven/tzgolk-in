# Bash tool inputs (commands, inline scripts and code edits) recovered from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/ 70fd10a3-2358-434a-988c-466f8bf991fc.jsonl
# between 2026-12-03T16:30 and 2026-12-04T14:10 UTC (matching ['branch_run.sh', 'ladder.py init', 'watchdog.sh c2']); verbatim, in order. Paths under data/ are the data.nosync symlink. Code edits shown here were later committed (see the record).
# Never committed. Copied by the 2026-12-21 Wingspan backfill.

# ---- 2026-12-03T16:55:03 UTC ----
python3 tools/ladder.py init --run c2a --players 2 --sets core \
 --set sims=200 --set full_prob=0.5 --set temp_moves=40 --set mix=0.5 \
 --set games=3000 --set bootstrap_games=3000 --set window_games=20000 \
 --set width=128 --set blocks=3 --set steps=3000 --set batch=512 --set lr=0.0003 --set wd=0.01 \
 --set card_drop=0.7 --set drop_mode=rescale --set value_weight=0.5 --set val_games=500 \
 --set warm_from=best --set gate=sprt --set keep_replay=1 --set threads=6 --set train_threads=4 \
 --set net_opts=greedy3=0,blas=1,fastdet=1 --set device=mps --set train_prefetch=8 2>&1 | tail -15; cat data/runs/c2a/config.json | python3 -c "import json,sys; c=json.load(sys.stdin); print({k:c[k] for k in ['players','sets','games','bootstrap_games','threads','reservoir','panel','device','net_opts']})"

# ---- 2026-12-03T16:55:22 UTC ----
ps aux | grep -E "caffeinate" | grep -v grep | awk '{print substr($0, index($0,$11))}'; nohup tools/watchdog.sh c2a > data/runs/c2a/watchdog.log 2>&1 &
sleep 5; cat data/runs/c2a/watchdog.log; cat data/runs/c2a/status.json 2>/dev/null | head -20

# ---- 2026-12-03T18:05:26 UTC ----
while kill -0 29095 2>/dev/null; do sleep 20; done; tail -4 data/runs/c2a/supervisor.out; tail -1 data/runs/c2a/ledger.jsonl | python3 -c "import json,sys;r=json.loads(sys.stdin.read());print('gen',r['gen'],'accepted',r['accepted'],'gate',r['gate']['win_share'],'anchor',r['anchor']['win_share'],r['anchor']['centred_score'])"; tools/branch_run.sh c2a c2b sims=400 && mkdir -p data/runs/c2b/xarena && nohup tools/watchdog.sh c2b > data/runs/c2b/watchdog.log 2>&1 & sleep 5; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && nohup python3 tools/xarena_watch.py --run c2b >> data/runs/c2b/xarena/watch.log 2>&1 & sleep 30; ps -axo pid,command | grep -E "c2b" | grep -v grep

# ---- 2026-12-03T18:11:30 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && python3 tools/explog.py add --id c2b-sims400 --tier run --hypothesis "Self-play at 400 simulations (vs 200) gives better policy/value targets and a stronger 2p core net per hour" --flag "sims=400 (branched from c2a gen5, tools/branch_run.sh)" --decision running --note "c2a paused at gen5 (NO-WATCHDOG). Compare c2b vs c2a: anchor centred score vs rollout, and xarena margin vs bmboucher net (note c2b's xarena uses its own 400-sim spec)" | tail -1; cd ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory && python3 - <<'EOF'
p='xbridge-external-ai.md'; s=open(p).read()
s=s.replace("**How to apply:**","2026-12-03 13:10: c2a paused after gen5 (data/runs/c2a/NO-WATCHDOG; remove it + start tools/watchdog.sh c2a to resume). c2b = c2a branched at gen5 with sims=400 via tools/branch_run.sh (hardlinked replay/nets, BRANCH.json; export hides copied gens). c2a SPRT was 4p thresholds through gen5; fixed to 0.5/0.55.\n\n**How to apply:**")
open(p,'w').write(s)
EOF

# ---- 2026-12-03T20:22:04 UTC ----
ps -axo pid,command | grep -E "train_forever|watchdog.sh" | grep -v grep; tools/branch_run.sh c2b c2c width=256 blocks=6 value_q=0.5 fresh_steps=20000 steps=4000 sims=200 games=6000 window_games=40000 threads=12 && rm -f data/runs/c2c/NO-WATCHDOG data/runs/c2c/STOP && cat data/runs/c2c/config.json | python3 -c "import json,sys;c=json.load(sys.stdin);print({k:c[k] for k in ['players','sims','mix','width','blocks','value_q','fresh_steps','steps','games','window_games','threads','sprt_p0','sprt_p1','warm_from']})"

# ---- 2026-12-03T20:22:14 UTC ----
mkdir -p data/runs/c2c/xarena && (nohup tools/watchdog.sh c2c > data/runs/c2c/watchdog.log 2>&1 &) && (nohup python3 tools/xarena_watch.py --run c2c >> data/runs/c2c/xarena/watch.log 2>&1 &) ; sleep 60; ps -axo pid,command | grep -E "c2c" | grep -v grep | cut -c1-200; tail -2 data/runs/c2c/supervisor.out

# ---- 2026-12-03T22:41:56 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && cat tools/branch_run.sh | head -60; ls data/runs/c2c; cat data/runs/c2c/BRANCH.json; grep -n "c2c" ~/.claude/scheduled-tasks/wingspan-dashboard-refresh/SKILL.md tools/dashboard_export.py | head

# ---- 2026-12-03T22:42:09 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && kill 46932; rm -f data/runs/c2c/STOP; tools/branch_run.sh c2c c2d games=12000 window_games=1000000 && python3 -c "import json;c=json.load(open('data/runs/c2d/config.json'));print({k:c[k] for k in ('games','window_games','width','blocks','value_q','steps','sims','threads')})" && rm -f data/runs/c2d/NO-WATCHDOG data/runs/c2d/STOP; ls data/runs/c2d; (nohup tools/watchdog.sh c2d > data/runs/c2d/watchdog.log 2>&1 &) && (nohup python3 tools/xarena_watch.py --run c2d >> data/runs/c2d/xarena/watch.log 2>&1 &); sleep 90; cat data/runs/c2d/status.json | head -12; tail -3 data/runs/c2d/supervisor.log

# ---- 2026-12-04T13:51:34 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data.nosync/runs/c2d && touch NO-WATCHDOG STOP && pkill -f "watchdog.sh c2d"; sleep 1; pgrep -f "watchdog.sh c2d" || echo "watchdog gone"; tail -2 supervisor.log; python3 -c "import json;s=json.load(open('status.json'));print(s['building'],s.get('selfplay_progress',{}).get('games'))"

# ---- 2026-12-04T14:03:21 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && python3 tools/ladder.py init --help 2>&1 | head -30; ls data/runs/c2a/; cat data/runs/c2a/config.json | head -5

# ---- 2026-12-04T14:03:30 UTC ----
python3 tools/ladder.py init --run c3a --players 2 --sets core > /dev/null && python3 - <<'EOF'
import json,subprocess
c=json.load(open("data/runs/c2d/config.json"))
c["net_opts"]="greedy3=0,blas=1,fastdet=1,xp=0.3"
c["steps"]=4000
c["bootstrap_games"]=6000
sets=[f"{k}={v}" for k,v in c.items() if not isinstance(v,(list,dict))]
args=["python3","tools/ladder.py","config","--run","c3a"]
for s in sets: args+=["--set",s]
subprocess.run(args,check=True,capture_output=True)
n=json.load(open("data/runs/c3a/config.json"))
diff={k:(n.get(k),c[k]) for k in c if not isinstance(c[k],(list,dict)) and n.get(k)!=c[k]}
print("mismatch:",diff)
print({k:n[k] for k in ("players","sims","games","bootstrap_games","width","blocks","value_q","steps","window_games","net_opts","sprt_p0","sprt_p1","mix","threads")})
EOF
ls data/runs/c3a data/runs/c3a/bin; cmp data/runs/c3a/bin/selfplay target/release/selfplay && echo "bin pinned = current build"

