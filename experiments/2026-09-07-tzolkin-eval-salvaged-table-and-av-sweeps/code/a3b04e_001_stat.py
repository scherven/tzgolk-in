# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a3b04e991bee6808b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T22:36:01.996Z Bash -> $SP/an/stat.py
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; mkdir -p $SP/an; cat > $SP/an/stat.py <<'EOF'
"""Mean centred score with a 95% CI over rotation blocks, one file per variant.

The block is the independent unit (four games sharing a seed, one per seat), so
n is the row count, not the game count.  Optionally pairs two files on seed and
reports the paired difference, which kills the seed variance.
"""
import json, sys, math

def load(p):
    d = {}
    for l in open(p):
        l = l.strip()
        if not l: continue
        r = json.loads(l)
        d[r["seed"]] = r
    return d

def ci(xs):
    n = len(xs)
    if n < 2: return (float('nan'),)*4
    m = sum(xs)/n
    v = sum((x-m)**2 for x in xs)/(n-1)
    se = math.sqrt(v/n)
    return m, m-1.96*se, m+1.96*se, se

def p2(m, se):
    if se == 0 or se != se: return float('nan')
    z = abs(m/se)
    return math.erfc(z/math.sqrt(2))

def main():
    files = sys.argv[1:]
    base = None
    print(f"{'variant':<22}{'n':>5}{'centred':>9}{'95% CI':>20}{'win':>7}   {'paired vs 1st':>26}")
    for i, f in enumerate(files):
        tag = f.split('/')[-1].replace('.jsonl','')
        d = load(f)
        xs = [r["centred"] for r in d.values()]
        m, lo, hi, se = ci(xs)
        w = sum(r["win"] for r in d.values())/len(d)
        pair = ""
        if base is None:
            base = d
        else:
            common = sorted(set(base) & set(d))
            ds = [d[s]["centred"] - base[s]["centred"] for s in common]
            if ds:
                dm, dlo, dhi, dse = ci(ds)
                pair = f"{dm:+7.3f} ({dlo:+6.2f},{dhi:+6.2f}) p={p2(dm,dse):.4f} n={len(common)}"
        print(f"{tag:<22}{len(xs):>5}{m:>9.3f}  ({lo:+6.2f},{hi:+6.2f}){w:>7.3f}   {pair}")

main()
EOF
python3 $SP/an/stat.py $SP/evalx/out/null-mcts.jsonl $SP/evalx/out/t1-mcts256.jsonl $SP/evalx/out/m256-diff.jsonl $SP/evalx/out/m256-top.jsonl $SP/evalx/out/m256-chichen.jsonl