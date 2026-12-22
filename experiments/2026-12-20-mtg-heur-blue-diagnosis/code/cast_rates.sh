# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T02:59:33.324Z UTC).
# Runs castrate.py on the three self-play files and summarises cast rate and win-when-cast by colour.
S=/private/tmp/claude-501/s/619014157578/scratchpad && sed -i '' "s/won = g\['winner'\]==g\['seats'\]\[p\] if g\['winner'\]>=2 else g\['winner'\]==p/won = g['winner']==g['seats'][p]/" $S/castrate.py && for p in heur net phase; do nice -n 15 python3.12 $S/castrate.py data.nosync/heur-lab/sp/sp-$p.jsonl $S/cast-$p.json & done; wait
python3.12 - <<'EOF'
import json,sys,re,collections
sys.path.insert(0,'tools'); import text_value as tv
S='/private/tmp/claude-501/s/619014157578/scratchpad'
gih=json.load(open('data.nosync/heur-lab/sp/sp-heur.gih.json'))['cards']
names=[n for n in gih]
def ci(n): return ''.join((tv.face(n) or {}).get('color_identity') or [])
# unsupported markers
bad=collections.Counter(); badc=collections.defaultdict(list)
for n in names:
    f=tv.face(n); s=json.dumps({k:f.get(k) for k in ('abilities','triggers','static_abilities','replacements','keywords')})
    hits=set(re.findall(r'"(Unimplemented|Unknown|Unsupported|Unparsed|Raw)[A-Za-z]*"',s))
    if hits: badc[ci(n) if len(ci(n))==1 else 'multi/col'].append(n)
for c in 'WUBRG':
    mono=[n for n in names if ci(n)==c]
    print(c,len(mono),'with unsupported markers:',len(badc[c]),badc[c][:8])
EOF
