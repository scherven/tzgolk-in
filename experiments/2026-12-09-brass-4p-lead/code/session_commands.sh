# Source: Claude Code session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl
# (~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/), Bash tool calls copied verbatim.
# What: habits of 4p-lead vs 4p-b at matched training
# Timestamps are UTC (local time = UTC-5). Scratchpad paths under /private/tmp no longer exist.
# These commands were never committed; committed tools they call are cited in the README.

# ---- 2026-12-10T14:38:30Z  tool_use toolu_01GYSebt31Ec1dZyp3zxDiDW
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in; H=brass/data.nosync/habits; brass/ai/target/release/habits brass/data.nosync/runs/4p-lead --every 100 --out $H/4p-lead.jsonl 2>&1 | tail -2; brass/ai/target/release/habits brass/data.nosync/runs/4p-b --every 100 --out $H/4p-b.jsonl 2>&1 | tail -1; /usr/local/bin/python3.12 -c "
import json
L={r['iter']:r for r in map(json.loads,open('$H/4p-lead.jsonl'))}
B={r['iter']:r for r in map(json.loads,open('$H/4p-b.jsonl'))}
print(sorted(L)[:3], sorted(L)[-3:], sorted(B)[-3:]); print(list(next(iter(L.values())).keys()))
"

# ---- 2026-12-10T14:38:57Z  tool_use toolu_01ESEjoJMH4V9BGVJYWD1Daq
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in; H=brass/data.nosync/habits; /usr/local/bin/python3.12 -c "
import json
L={r['iter']:r['habits'] for r in map(json.loads,open('$H/4p-lead.jsonl'))}
B={r['iter']:r['habits'] for r in map(json.loads,open('$H/4p-b.jsonl'))}
near=lambda d,i: d[min(d,key=lambda k:abs(k-i))], min(B,key=lambda k:abs(k-0))
nb=lambda i: min(B,key=lambda k:abs(k-i))
names=list(L[0].keys())
ks=[0,400,800,1200,1600,2000]
print('habit'.ljust(18)+''.join(f'L{k:<5}B{nb(780+k):<6}' for k in ks))
for n in names:
    print(n.ljust(18)+''.join(f'{L[k][n]:6.2f}{B[nb(780+k)][n]:7.2f} ' for k in ks))
"
