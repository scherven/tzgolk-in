# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a610c89b7deabad6f.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T14:55:38.711Z Bash -> $F7/upsum.py
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; F7=$S/f7
cat > $F7/upsum.py <<'PY'
import json,glob,math,sys,os
def tcrit(df):
    z=1.9599639845400545
    if df<1: return float('inf')
    g1=(z**3+z)/4.0; g2=(5*z**5+16*z**3+3*z)/96.0
    g3=(3*z**7+19*z**5+17*z**3-15*z)/384.0; g4=(79*z**9+776*z**7+1482*z**5-1920*z**3-945*z)/92160.0
    return z+g1/df+g2/df**2+g3/df**3+g4/df**4
def summ(xs):
    n=len(xs)
    if n<2: return (n, xs[0] if xs else 0.0, float('inf'))
    m=sum(xs)/n; var=sum((x-m)**2 for x in xs)/(n-1)
    return (n,m,tcrit(n-1)*math.sqrt(var/n))
pats=sys.argv[1:] or ['*.jsonl']
fs=[]
for p in pats: fs+=sorted(glob.glob(p))
hdr=f"{'file':26s} {'n':>4s} {'lvl c':>6s} {'lvl b':>6s} {'d(lvl)':>21s} {'early c':>7s} {'d(early)':>19s} {'t3 c':>6s} {'centred':>18s}"
print(hdr)
for f in fs:
    seen=set(); rows=[]
    for l in open(f):
        l=l.strip()
        if not l: continue
        r=json.loads(l)
        if r['seed'] in seen: continue
        seen.add(r['seed']); rows.append(r)
    if not rows: continue
    has_e='c_early' in rows[0]
    n,dl,cl=summ([r['c_lvl']-r['b_lvl'] for r in rows])
    _,ml,_=summ([r['c_lvl'] for r in rows]); _,bl,_=summ([r['b_lvl'] for r in rows])
    if has_e:
        _,me,_=summ([r['c_early'] for r in rows])
        _,de,ce=summ([r['c_early']-r['b_early'] for r in rows])
    else:
        me,de,ce=float('nan'),float('nan'),float('inf')
    _,mt3,_=summ([r['c_t3'] for r in rows])
    _,sc,csc=summ([r['centred'] for r in rows])
    s1='*' if abs(dl)>cl else ' '
    s2='*' if abs(de)>ce else ' '
    s3='*' if abs(sc)>csc else ' '
    print(f"{os.path.basename(f)[:-6]:26s} {n:4d} {ml:6.3f} {bl:6.3f} {dl:+7.3f}[{dl-cl:+6.3f},{dl+cl:+6.3f}]{s1} {me:7.3f} {de:+6.3f}[{de-ce:+6.3f},{de+ce:+6.3f}]{s2} {mt3:6.3f} {sc:+6.2f}[{sc-csc:+6.2f},{sc+csc:+6.2f}]{s3}")
PY
cd $F7/up && python3 $F7/upsum.py '*.jsonl'