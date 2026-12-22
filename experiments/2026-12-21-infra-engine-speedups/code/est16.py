"""Estimate of the engine crate's machine code at 16 units: copies per function counted in the 16-unit release library (bitcode) x function size in NEW.
Limits: release differs from iter in link-time optimisation and incremental files; functions missing on one side are left out and counted."""
import collections, os, re, subprocess, sys
T, REL = sys.argv[1:3]
exec(open(os.path.dirname(os.path.abspath(__file__)) + "/features.py").read().split("F = {")[0].replace("sys.argv[1]", "T"))
key = lambda s: re.sub(r"Cs[0-9A-Za-z]+_", "C_", re.sub(r"\.llvm\.\d+$", "", s))
rel = collections.Counter(key(x) for x in subprocess.run(["/opt/homebrew/opt/llvm@23/bin/llvm-nm", "--defined-only", "-j", REL], capture_output=True, text=True).stdout.split("\n") if x.startswith("__R"))
now = collections.defaultdict(list); name = {}
for m, v in inst.items():
    if m.startswith("__R"): now[key(m)] += v; name[key(m)] = d[m]
O = collections.defaultdict(lambda: [0, 0, 0]); typ = collections.defaultdict(lambda: [0, 0]); miss = [0, 0]
for k, v in now.items():
    w = way(name[k]); one = max(v); c = rel.get(k, 0)
    if not c: miss[0] += 1; miss[1] += one; c = 1
    e = c * sum(v) / len(v); O[w][0] += sum(v); O[w][1] += e; O[w][2] += one
    q = re.match(r"<((?:phase_ast|engine)::[\w:]+) as core::clone::Clone>::clone$", name[k])
    if q: typ[q[1]][0] += e; typ[q[1]][1] += one
print(f"functions in NEW not found in the 16-unit library: {miss[0]} of {len(now)}, {miss[1] / 1e6:.1f} MB; counted as one copy")
print(f"{'':8}{'256 units':>10}{'16 (est.)':>11}{'one copy':>10}  MB"); [print(f"{w:8}{a / 1e6:10.1f}{b / 1e6:11.1f}{c / 1e6:10.1f}") for w, (a, b, c) in sorted(O.items(), key=lambda x: -x[1][0])]
print(f"{'all':8}" + "".join(f"{sum(o[i] for o in O.values()) / 1e6:{n}.1f}" for i, n in ((0, 10), (1, 11), (2, 10))))
s = sorted(((a - b, k) for k, (a, b) in typ.items()), reverse=True); print("saved at 16 units by a Clone that isn't inline, top N types:", {n: round(sum(x[0] for x in s[:n]) / 1e6, 1) for n in (5, 10, 20, 40, 400)}); print([(k.split("::")[-1], round(x / 1e3)) for x, k in s[:12]])
