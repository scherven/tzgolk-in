# Source: Claude Code session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl
# (~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/), Bash tool calls copied verbatim.
# What: sells/cotton probes that motivated 4p-cotton, and the NaN post-mortem of the first attempt
# Timestamps are UTC (local time = UTC-5). Scratchpad paths under /private/tmp no longer exist.
# These commands were never committed; committed tools they call are cited in the README.

# ---- 2026-12-09T18:17:51Z  tool_use toolu_019mthJbyoPhsUfar3nHFt94
cd /private/tmp/claude-501/s/849639340698/scratchpad && cat > sells.py <<'EOF'
import json, urllib.request, urllib.parse, collections, sys
B = "http://127.0.0.1:8795"
NET = "net:/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, **q):
    req = urllib.request.Request(B + path + "?" + urllib.parse.urlencode(q), method="POST")
    return json.load(urllib.request.urlopen(req, timeout=600))
IND = ["cotton", "coal", "iron", "manu", "pottery", "brewery", "links", "other"]
games = int(sys.argv[1]); src = collections.Counter(); acts = collections.Counter(); sells = collections.Counter(); builds = collections.Counter()
scores = []
for d in range(games):
    call("/api/new", n=4, deal=500 + d, seats="|".join([NET] * 4))
    j = call("/api/run", until="end")
    log = call("/api/log")
    for r in log["rows"]:
        if r["kind"] != 0: continue
        t = r["text"]; acts[t.split(":")[0].split(" ")[0]] += 1
        if t.startswith("Sell"): sells[t.split(" at ")[0].replace("Sell ", "").rsplit(" ", 1)[0]] += 1
        if t.startswith("Build"): builds[t.split(" on ")[0].replace("Build ", "").rsplit(" ", 1)[0]] += 1
    for p in j["state"]["players"]:
        for k, v in enumerate(p["vp_src"]): src[IND[k]] += v
    scores += j["state"]["scores"]
    print(f"game {d+1}/{games} scores {j['state']['scores']}", file=sys.stderr, flush=True)
n = games * 4
print(f"{games} games; mean score {sum(scores)/n:.1f}")
print("main actions per player-game:", {k: round(v / n, 1) for k, v in acts.most_common()})
print("sells per player-game by industry:", {k: round(v / n, 2) for k, v in sells.most_common()})
print("builds per player-game by industry:", {k: round(v / n, 2) for k, v in builds.most_common()})
print("VP per player by source:", {k: round(v / n, 1) for k, v in src.items()})
EOF
python3 sells.py 12 2>&1 | tail -6

# ---- 2026-12-09T18:18:20Z  tool_use toolu_01WqHS9vQicAT7ATyKeSLLy7
cd /private/tmp/claude-501/s/849639340698/scratchpad && cat > cotton.py <<'EOF'
import json, urllib.request, urllib.parse, sys
B = "http://127.0.0.1:8795"
NET = "net:/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-b/nets/latest"
def call(path, method="GET", **q):
    req = urllib.request.Request(B + path + "?" + urllib.parse.urlencode(q), method=method)
    return json.load(urllib.request.urlopen(req, timeout=600))
res = []
for deal in (600, 601, 602):
    call("/api/new", "POST", n=4, deal=deal, seats="|".join([NET] * 4))
    call("/api/run", "POST", until="end")
    log = call("/api/log")["rows"]
    tried = 0
    for pos, r in enumerate(log):
        if r["kind"] != 0 or r["era"] != 0 or pos % 3: continue
        P = call("/api/position", pos=pos)
        th = P["taken"]["think"]
        legal = P["legal"]
        cot = [i for i, a in enumerate(legal) if a["text"].startswith("Build Cotton Mill")]
        if not cot: continue
        best = max(cot, key=lambda i: th["prior"][i])
        c = call("/api/check", pos=pos, advisor=NET, base=P["taken"]["action"], actions=legal[best]["id"], n=200)
        row = next(x for x in c["rows"] if x["action"] == legal[best]["id"])
        res.append((row["diff"], row["ci"]))
        print(f"deal {deal} pos {pos} round {r['round']}: cotton '{legal[best]['text'][:60]}' policy {100*th['prior'][best]:.2f}% "
              f"vs played '{P['taken']['text'][:45]}': {row['diff']:+.1f} ± {row['ci']:.1f}", flush=True)
        tried += 1
        if tried >= 4: break
m = sum(d for d, _ in res) / len(res)
print(f"\n{len(res)} positions: cotton minus the net's move, mean {m:+.1f} VP; cotton better in {sum(d - c > 0 for d, c in res)}, worse in {sum(d + c < 0 for d, c in res)}")
EOF
python3 cotton.py

# ---- 2026-12-09T19:46:02Z  tool_use toolu_01CCG5wiXfLFfnntqq5LWXNF
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/4p-cotton && python3 - <<'EOF'
import json
rows=[json.loads(l) for l in open('log.jsonl')]
for r in rows[84:100]:
    print(r['iter'], round(r['mean_score'],1), r['ent_act'], r.get('kl'), r.get('approx_kl'), {k:v for k,v in r.items() if k in ('pg_loss','v_loss','clipfrac','grad_norm','plan_forced','plan_games','records')})
print(sorted(rows[85].keys()))
EOF
grep -n "nan\|NaN\|error\|Traceback" ppo.log | head; ls nets | tail -3
