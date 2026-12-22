# Bash tool inputs (commands, inline scripts and code edits) recovered from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/ 70fd10a3-2358-434a-988c-466f8bf991fc.jsonl
# between 2026-12-04T13:40 and 2026-12-04T14:30 UTC (matching ['shadow29', 'gen29', 'c2-tuck-diag']); verbatim, in order. Paths under data/ are the data.nosync symlink. Code edits shown here were later committed (see the record).
# Never committed. Copied by the 2026-12-21 Wingspan backfill.

# ---- 2026-12-04T13:48:01 UTC ----
wc -l data/experiments/c2-tuck-diag/gen29.jsonl; tail -2 data/experiments/c2-tuck-diag/gen29.log; python3 /private/tmp/claude-501/s/903578138497/scratchpad/boards.py data/experiments/c2-tuck-diag/gen29.jsonl

# ---- 2026-12-04T13:49:06 UTC ----
sleep 60; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/experiments/c2-tuck-diag && wc -l shadow29.shadow.jsonl; head -3 shadow29.shadow.jsonl; python3 -c "
import json,collections as C
r=[json.loads(l) for l in open('shadow29.shadow.jsonl')]
print(C.Counter(x['frame'] for x in r).most_common(20))"

# ---- 2026-12-04T13:49:08 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data/experiments/c2-tuck-diag && wc -l shadow29.shadow.jsonl; head -2 shadow29.shadow.jsonl; python3 -c "
import json,collections as C
r=[json.loads(l) for l in open('shadow29.shadow.jsonl')]
print(C.Counter(x['frame'] for x in r).most_common(20))"

# ---- 2026-12-04T13:49:14 UTC ----
python3 -c "
import json,collections as C
r=[json.loads(l) for l in open('shadow29.shadow.jsonl')]
for f in ('ChooseAction','PlayHabitat','OfferBrown','Power(TuckHand','DrawCards'):
    print(f, [(x['theirs'],x['ours']) for x in r if x['frame']==f][:6])"; grep -n "ChooseAction" /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/src/frame.rs | head -3

# ---- 2026-12-04T13:51:14 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data.nosync/experiments/c2-tuck-diag && tail -1 shadow29.log; wc -l shadow29.shadow.jsonl; python3 -c "
import json,collections as C
r=[json.loads(l) for l in open('shadow29.shadow.jsonl')]
for f in ('FoodBonus','EggBonus','CardBonus'):
    xs=[x for x in r if x['frame']==f]
    print(f,len(xs),C.Counter((x['theirs'],x['ours']) for x in xs).most_common())"

# ---- 2026-12-04T13:51:51 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && python3 tools/explog.py add --id c2d-steps8k-result --tier 1 --hypothesis "8000 steps/gen breaks the c2d plateau" --flag "c2d gens 21-29 at steps=8000" --baseline "c2d gens 15-19 (xarena mean -18.5)" --metric "xarena margin vs bmboucher net" --result -19.0 --ci 1.3 --threshold "" --decision "reject: no gain; c2d stopped at gen 29 (gen 30 self-play interrupted)" --note "4/9 accepted; anchor 7.5-9.2; xarena flat. Diagnosis: tucked-card gap -8.6 pts/game, see data/experiments/c2-tuck-diag"

# ---- 2026-12-04T13:53:11 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && cargo build --release --bin xarena 2>&1 | grep -E "^error|Finished" -A6 | head -20 && python3 /private/tmp/claude-501/s/903578138497/scratchpad/shadow.py data/experiments/c2-tuck-diag/shadow29.shadow.jsonl

# ---- 2026-12-04T13:55:52 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/data.nosync/experiments/c2-tuck-diag && cat /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/ff16b729-a7fe-44b1-8966-4bea9309076d/tasks/bhtooy2b5.output; python3 /private/tmp/claude-501/s/903578138497/scratchpad/sides.py shadow29b.shadow.jsonl | tee sides29b.json; python3 /private/tmp/claude-501/s/903578138497/scratchpad/bd.py shadow29b.jsonl shadow29.jsonl gen29.jsonl

# ---- 2026-12-04T13:56:06 UTC ----
python3 - <<'EOF'
import json,collections as C
r=[json.loads(l) for l in open('shadow29.shadow.jsonl')]
for f in ("FoodBonus","EggBonus","CardBonus"):
    xs=[x for x in r if x['frame']==f]
    print(f,len(xs),"theirs took",round(sum(x['theirs']!='Stop' for x in xs)/len(xs),3),"our search in same spot",round(sum(x['ours']!='Stop' for x in xs)/len(xs),3))
TUCK={"Barn Swallow","House Finch","American Robin","Purple Martin","Violet-Green Swallow","Dark-Eyed Junco","Red-Winged Blackbird","Bushtit","Tree Swallow","Cedar Waxwing","Common Grackle","Brewer's Blackbird","Yellow-Headed Blackbird","Pine Siskin","Chimney Swift","Northern Rough-Winged Swallow","Bank Swallow","Cliff Swallow"}
g=[json.loads(l) for l in open('gen29.jsonl')]+[json.loads(l) for l in open('shadow29b.jsonl')]
n=len(g); u=t=0; nu=nt=0
for x in g:
    o=x['our_seat']
    u+=sum(b['bird'] in TUCK for b in x['boards'][o]['birds']); t+=sum(b['bird'] in TUCK for b in x['boards'][1-o]['birds'])
    nu+=len(x['boards'][o]['birds']); nt+=len(x['boards'][1-o]['birds'])
print("games",n,"tuck birds/game us",round(u/n,2),"them",round(t/n,2),"birds/game",round(nu/n,2),round(nt/n,2))
# bonus card scoring
bu=C.Counter(); bt=C.Counter()
for x in g:
    o=x['our_seat']
    for b in x['boards'][o]['bonus']: bu[b]+=1
    for b in x['boards'][1-o]['bonus']: bt[b]+=1
print("bonus cards held/game us",round(sum(bu.values())/n,2),"them",round(sum(bt.values())/n,2))
EOF
grep -o '"name":"[^"]*Tucked\|tucked' /dev/null; 

# ---- 2026-12-04T13:57:41 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan && python3 tools/explog.py add --id c2-diag-tuck --tier 1 --hypothesis "c2d's plateau vs bmboucher's net comes from a strategy blind spot, not net capacity" --flag "xarena --shadow + final boards, c2d gen29, 800 games" --baseline "bmboucher net" --metric "score breakdown gap; shadow agreement" --result -8.6 --ci 0.5 --threshold "" --decision "measured: tucked cards -8.6 of -19.2 pts/game; tuck birds 0.33 vs 1.16/game; agree 31% on their tuck-bird plays vs 57% others; we pay food->egg 77% vs 36%. Suspect greedy3 playout (max printed points, eggs first)" --note "report https://claude.ai/artifact/7nBokeXpovmKABrfNeuiQ8; data data/experiments/c2-tuck-diag"

# ---- 2026-12-04T14:04:45 UTC ----
sed -i '' 's/(c2a, c2b, c2c and c2d are paused with NO-WATCHDOG)/(c2a, c2b, c2c and c2d are paused with NO-WATCHDOG; c3a runs)/' ~/.claude/scheduled-tasks/wingspan-dashboard-refresh/SKILL.md && python3 tools/explog.py add --id c3a-xp-playout --tier 1 --hypothesis "An exploratory early playout (uniform bird choice + eps 0.3 in rounds 1-2) lets self-play discover tuck engines" --flag "net_opts xp=0.3 (xpr=2); c3a from scratch, else c2d settings (w256b6, q50, 12k games, all-window, 4000 steps, 6000 bootstrap)" --baseline "c2a-c2d (tucked ~3 pts/game vs their 11; xarena ~-19)" --metric "xarena margin and tucked points per gen; gate/anchor" --result "" --ci "" --threshold "" --decision "running" --note "sanity: gen29 xp vs gen29 0.48+-0.06; gen29 xp vs their net -13.3+-2.8 (same seeds w/o xp -14.7), tucked 3.9 vs 3.3" && cat >> ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory/xbridge-external-ai.md <<'EOF'

2026-12-04: diagnosis (artifact 7nBokeXpovmKABrfNeuiQ8): c2d loses -8.6 of -19 pts on tucked cards; greedy3 playout (max printed points, eggs first) blamed — user agrees. Added playout opts xp=E,xpr=R (Playout::Greedy3X) and xarena --shadow. c2d stopped at gen 29. c3a = fresh run, c2d settings + net_opts xp=0.3, started 09:03. User wants c* replay deleted (~100 GB) — awaiting explicit confirm.
EOF
echo ok

