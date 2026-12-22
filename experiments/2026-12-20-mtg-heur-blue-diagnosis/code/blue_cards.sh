# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T03:00:20.658Z UTC).
# Per blue card: self-play vs 17Lands, cast rate.
python3.12 - <<'EOF'
import json,sys
sys.path.insert(0,'tools'); import text_value as tv
S='/private/tmp/claude-501/s/619014157578/scratchpad'
M={'White':'W','Blue':'U','Black':'B','Red':'R','Green':'G'}
hu=json.loads((tv.D/"human/FDN-gih.json").read_text())["cards"]
ph=json.load(open('data.nosync/heur-lab/sp/sp-phase.gih.json'))['cards']
he=json.load(open('data.nosync/heur-lab/sp/sp-heur.gih.json'))['cards']
C=json.load(open(f'{S}/cast-phase.json'))
def ci(n): f=tv.face(n); return ''.join(sorted(M[x] for x in (f or {}).get('color_identity') or []))
rows=[]
for n,v in ph.items():
    if ci(n)!='U' or v['gih_games']<300 or n not in hu: continue
    h=hu[n].get('gih_wr') if isinstance(hu[n],dict) else hu[n]
    if h is None: continue
    c=C.get(n,[1,0])
    f=tv.face(n); typ='/'.join(f['card_type']['core_types'])
    flash='Flash' in json.dumps(f.get('keywords'))
    rows.append((v['gih_wr']-h,n,v['gih_wr'],he.get(n,{}).get('gih_wr'),h,c[1]/c[0],typ,flash))
rows.sort()
print('delta  phase  heur   17L  castrate type')
for r in rows: print('%+.3f %.3f %s %.3f %.2f %-12s %s %s'%(r[0],r[2],'%.3f'%r[3] if r[3] else '  -  ',r[4],r[5],r[6],'FLASH' if r[7] else '',r[1]))
EOF
