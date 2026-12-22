"""How often the same function is compiled: within one crate (one copy per code unit) and again in later crates. usage: dups.py TARGET/iter"""
import collections, glob, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
LL = "/opt/homebrew/opt/llvm@23/bin/"
T = sys.argv[1]
def kind(s):
    if re.search(r"[dD]eserialize|serde(_core)?::de::|Visitor|visit_|serde_ignored", s): return "Deserialize"
    if re.search(r"[sS]erialize|serde(_core)?::ser::", s): return "Serialize"
    if re.search(r"drop_glue|drop_in_place|ops::drop::Drop", s): return "drop"
    if re.search(r"clone::Clone|to_vec|::clone\b", s): return "Clone"
    if re.search(r"cmp::(PartialEq|PartialOrd|Ord|Eq)|hash::Hash|SlicePartialEq|SpecPartialEq", s): return "cmp/hash"
    if re.search(r"fmt::(Debug|Display|Write)", s): return "Debug"
    return "logic"
inst = collections.defaultdict(list)   # symbol -> [(crate, size)]
for c in ("phase_ast", "phase_parser", "engine", "draft_core", "phase_ai", "mtg_room", "mtg_ai"):
    f = max(glob.glob(f"{T}/build/*/*/out/lib{c}-*.rlib"), key=os.path.getmtime)
    prev = None
    for l in subprocess.run(["nm", "-n", "-s", "__TEXT", "__text", f], capture_output=True, text=True, errors="replace").stdout.splitlines():
        p = l.split(None, 2)
        if len(p) != 3 or not re.fullmatch(r"[0-9a-f]{16}", p[0]): prev = None; continue
        if p[2].startswith(("ltmp", "l_", "L")): continue
        a = int(p[0], 16)
        if prev and a >= prev[0]: inst[re.sub(r"\.llvm\.\d+$", "", prev[1])].append((c, a - prev[0]))
        prev = (a, p[2])
names = list(inst); r = subprocess.run([LL + "llvm-cxxfilt", "-_"], input="\n".join(names), capture_output=True, text=True).stdout.split("\n"); d = dict(zip(names, r))
def base(s):  # same function instantiated in two crates: the v0 name ends in the instantiating crate, which demangling drops
    return s
by = collections.defaultdict(list)
for k, v in inst.items(): by[base(d[k])] += v
K = collections.defaultdict(lambda: [0, 0, 0, 0, 0]); top = []
for s, v in by.items():
    k = K[kind(s)]; tot = sum(x[1] for x in v); mx = max(x[1] for x in v); one = {}
    for c, n in v: one[c] = max(one.get(c, 0), n)
    k[0] += tot; k[1] += mx; k[2] += tot - sum(one.values()); k[3] += sum(one.values()) - mx; k[4] += len(v); top.append((tot - mx, len(v), mx, s))
print(f"{'kind':12}{'compiled':>10}{'one copy':>10}{'extra copies in the same crate':>32}{'again in later crates':>24}{'functions':>11}")
for a, k in sorted(K.items(), key=lambda x: -x[1][0]): print(f"{a:12}{k[0] / 1e6:10.1f}{k[1] / 1e6:10.1f}{k[2] / 1e6:32.1f}{k[3] / 1e6:24.1f}{k[4]:11,}")
z = [sum(k[i] for k in K.values()) for i in range(5)]; print(f"{'all':12}{z[0] / 1e6:10.1f}{z[1] / 1e6:10.1f}{z[2] / 1e6:32.1f}{z[3] / 1e6:24.1f}{z[4]:11,}")
print("most repeated: extra KB, copies, one copy KB, name"); [print(f"{a / 1e3:8.0f}{n:5}{m / 1e3:8.0f}  {s[:120]}") for a, n, m, s in sorted(top, reverse=True)[:25]]
# --- which types carry the repeated Clone / == / drop code
for want, pat in (("Clone", r"^<(.+) as core::clone::Clone>::clone$"), ("cmp", r"^<(.+) as core::cmp::PartialEq>::(?:eq|ne)$"), ("drop", r"^core::ptr::drop_glue::<(.+)>$")):
    t = collections.Counter(); c = collections.Counter(); e = 0; allx = 0
    for a, n, m, s in top:
        if kind(s) not in ("Clone", "cmp/hash", "drop"): continue
        q = re.match(pat, s)
        if not q: continue
        allx += a; own = re.match(r"(phase_ast|phase_parser|engine|phase_ai|draft_core)::[\w:]+$", q[1])
        if own: t[q[1]] += a; c[q[1]] += n
        else: e += a
    o = t.most_common(); s = 0; marks = {}
    for i, (_, a) in enumerate(o, 1):
        s += a
        if i in (10, 20, 40, 80, 160, 320): marks[i] = round(s / 1e6, 1)
    print(f"\n{want}: extra copies {allx / 1e6:.1f} MB; phase's own types {sum(t.values()) / 1e6:.1f} MB in {len(o)} types; wrappers and containers (Box, Vec, Option, maps) {e / 1e6:.1f} MB; the top N types: {marks}")
    for k, a in o[:12]: print(f"   {a / 1e3:7.0f} KB {c[k]:4} copies  {k}")
