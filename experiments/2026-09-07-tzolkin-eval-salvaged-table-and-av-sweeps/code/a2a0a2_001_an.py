# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a2a0a2e009b6451b5.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T00:45:42.567Z Bash -> "$SP/an.py"
SP="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad"; mkdir -p "$SP"; cat > "$SP/an.py" <<'PY'
import sys, json, math, os, glob
def tcrit(df):
    # Cornish-Fisher about 1.96, matching record.rs t_crit_95
    z=1.9599639845400545
    if df<1: return float('inf')
    g1=(z**3+z)/4.0
    g2=(5*z**5+16*z**3+3*z)/96.0
    g3=(3*z**7+19*z**5+17*z**3-15*z)/384.0
    g4=(79*z**9+776*z**7+1482*z**5-1920*z**3-945*z)/92160.0
    return z+g1/df+g2/df**2+g3/df**3+g4/df**4
def summ(xs):
    n=len(xs)
    if n<2: return (n, sum(xs)/n if n else 0.0, float('nan'), float('inf'))
    m=sum(xs)/n
    var=sum((x-m)**2 for x in xs)/(n-1)
    sd=math.sqrt(var); se=sd/math.sqrt(n)
    return (n,m,sd,tcrit(n-1)*se)
def load(p):
    rows=[]
    for l in open(p):
        l=l.strip()
        if not l: continue
        try: rows.append(json.loads(l))
        except Exception: pass
    return rows
def one(p, key='centred'):
    rows=load(p)
    xs=[r[key] for r in rows if key in r]
    return summ(xs), rows
def paired(pa, pb, key='centred'):
    """paired difference a - b over shared seeds"""
    ra={r['seed']:r for r in load(pa)}
    rb={r['seed']:r for r in load(pb)}
    ks=sorted(set(ra)&set(rb))
    xs=[ra[k][key]-rb[k][key] for k in ks]
    return summ(xs)
if __name__=='__main__':
    args=sys.argv[1:]
    if args and args[0]=='-p':
        n,m,sd,ci=paired(args[1],args[2])
        print(f"paired {os.path.basename(args[1])} - {os.path.basename(args[2])}: n={n} {m:+.2f} [{m-ci:+.2f},{m+ci:+.2f}]")
        sys.exit()
    pats = args if args else ['*.jsonl']
    fs=[]
    for pa in pats: fs+= sorted(glob.glob(pa))
    for f in fs:
        (n,m,sd,ci),rows=one(f)
        if n==0: continue
        (wn,wm,wsd,wci),_=one(f,'win')
        star='*' if abs(m)>ci else ' '
        print(f"{os.path.basename(f)[:-6]:42s} n={n:4d}  centred {m:+7.2f} [{m-ci:+7.2f},{m+ci:+7.2f}] {star}  win {wm:.3f}")
PY
cd "$SP/ab" && python3 ../an.py '*.jsonl' 2>&1 | sort -t' ' -k1,1