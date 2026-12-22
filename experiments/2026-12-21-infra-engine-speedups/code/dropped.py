"""Engine crate, one copy per symbol: what the linker drops, by kind, module and serde format; and serde code by the format it reads or writes."""
import collections, glob, os, re, subprocess, sys
T = sys.argv[1]; B = sys.argv[2]
exec(open(os.path.dirname(os.path.abspath(__file__)) + "/features.py").read().split("def way")[0].replace('sys.argv[1]', 'T'))
exec("def way" + open(os.path.dirname(os.path.abspath(__file__)) + "/features.py").read().split("def way")[1].split("F = {")[0])
prog = set(l.split(None, 2)[2] for l in subprocess.run(["nm", "-s", "__TEXT", "__text", B], capture_output=True, text=True).stdout.splitlines() if len(l.split(None, 2)) == 3)
def fmt(s):
    for k, p in (("ignored", "serde_ignored"), ("Value", r"serde_json::value|value::(de|ser)::|serde_json::Value"), ("json text", r"serde_json::(de|ser|read)|StrRead|SliceRead"), ("Content", r"Content(Ref)?Deserializer|content::"), ("toml", "toml")):
        if re.search(p, s): return k
    return "other"
g = collections.defaultdict(lambda: [0, 0]); h = collections.defaultdict(lambda: [0, 0]); tot = [0, 0]; big = collections.Counter()
for m, v in inst.items():
    s = d[m]; w = way(s); o = max(v); u = m not in prog and not any(m == x for x in ()); tot[0] += o; tot[1] += o * u
    q = re.search(r"\b(phase_ast|phase_parser|engine)::(\w+)::(\w+)", s); mod = "::".join(q.groups()) if q else "library"
    g[w][0] += o; g[w][1] += o * u; h[(w, fmt(s))][0] += o; h[(w, fmt(s))][1] += o * u
    if u: big[(w, mod)] += o
print(f"one copy {tot[0] / 1e6:.1f} MB, dropped by the linker {tot[1] / 1e6:.1f} MB ({100 * tot[1] / tot[0]:.0f}%)")
for k, (a, b) in sorted(g.items(), key=lambda x: -x[1][0]): print(f"  {k:8}{a / 1e6:7.1f}  dropped {b / 1e6:5.1f}")
print("serde by format"); [print(f"  {k[0]:4}{k[1]:10}{a / 1e6:6.1f}  dropped {b / 1e6:5.1f}") for k, (a, b) in sorted(h.items(), key=lambda x: -x[1][0]) if k[0] in ("De", "Ser")]
print("dropped, by kind and module (MB)", [(k[0], k[1], round(v / 1e6, 2)) for k, v in big.most_common(22)])
