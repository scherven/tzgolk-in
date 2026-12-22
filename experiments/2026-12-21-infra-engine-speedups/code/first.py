import sys, collections
g = sys.argv[1]; runs = [open(f, errors="replace").read().split("\n") for f in sys.argv[2:]]
n = min(map(len, runs)); 
for i in range(n):
    if len({r[i] for r in runs}) > 1:
        print(f"== {g}: first difference at line {i} of {n}; {len({r[i] for r in runs})} variants")
        for j in range(max(0, i - 7), i): print("   before:", runs[0][j][:330])
        v = collections.defaultdict(list)
        for k, r in enumerate(runs): v[r[i]].append(k)
        for t, k in v.items(): print("   runs", k, t[:300])
        later = [j for j in range(i, n) if len({r[j] for r in runs}) > 1]; print(f"   lines that differ: {len(later)}, last {later[-1]}; kinds", collections.Counter(runs[0][j].split()[0] for j in later))
        # do the candidates / inputs ever differ?
        print("   issue hash differs anywhere:", any(len({r[j].split(" state ")[0] for r in runs}) > 1 for j in range(n) if runs[0][j].startswith("issue")), " offered differs:", any(len({r[j] for r in runs}) > 1 for j in range(n) if runs[0][j].startswith("offered")))
        break
else: print(g, "no difference in", len(runs), "runs")
