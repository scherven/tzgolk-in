# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-20T15:06:07.252Z UTC).
# Colour spread and rho vs 17Lands for each self-play player.
python3.12 - <<'EOF' 2>&1 | grep -v Warn
import json,sys
sys.path.insert(0,'tools'); import text_value as tv, card2vec as c1
def cc(n):
    f=tv.face(n); c=(f or {}).get('mana_cost') or {}
    sh=[str(x) for x in (c.get('shards') or [])] if c.get('type')=='Cost' else []
    return {col for col in c1.COLORS if any(col in x for x in sh)}
hu=json.load(open('data.nosync/human/FDN-gih.json'))['cards']
for src in ['sp-heur','sp-net','sp-phase','sp-phasedecks']:
    d=json.load(open(f'data.nosync/heur-lab/sp/{src}.gih.json')); c=d['cards']
    row=[]
    for col in c1.COLORS:
        a=[v['gih_wr'] for n,v in c.items() if v.get('gih_wr') and v['gih_games']>=300 and cc(n)=={col}]
        row.append(sum(a)/len(a) if a else float('nan'))
    # rank agreement with humans (all cards)
    pairs=[(v['gih_wr'],hu[n]['gih_wr']) for n,v in c.items() if v.get('gih_wr') and v['gih_games']>=300 and n in hu and hu[n].get('gih_wr') and hu[n]['gih_games']>=500]
    r=tv.spearman([p[0] for p in pairs],[p[1] for p in pairs])
    print(f"{src:14} games {d['games']:6}  " + "  ".join(f"{col[0]} {v:.3f}" for col,v in zip(c1.COLORS,row)) + f"  spread {max(row)-min(row):.3f}  rho vs 17L {r:.2f} (n={len(pairs)})")
EOF
sed -n 1,12p data.nosync/heur-lab/sp-steps.json | cut -c1-300 | tail -3
