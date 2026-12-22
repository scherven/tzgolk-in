"""Machine code compiled into each crate's rlib against what is left in the program after the linker dropped the unused.
usage: unused.py TARGET/iter BINARY OUT.json     Sizes are address differences between neighbouring symbols."""
import collections, json, re, subprocess, sys, glob, os
T, B, OUT = sys.argv[1:]
LL = "/opt/homebrew/opt/llvm@23/bin/"
def nm(path):
    """-> {symbol: size}, over all objects of an archive or of one program"""
    out = subprocess.run(["nm", "-n", "-s", "__TEXT", "__text", path], capture_output=True, text=True, errors="replace").stdout
    res, prev = collections.Counter(), None
    for l in out.splitlines():
        p = l.split(None, 2)
        if len(p) != 3 or not re.fullmatch(r"[0-9a-f]{16}", p[0]): prev = None; continue
        a = int(p[0], 16)
        if p[2].startswith(("ltmp", "l_", "L")): continue
        if prev and a >= prev[0]: res[prev[1]] += a - prev[0]
        prev = (a, p[2])
    return res
def demangle(names):
    names = list(names)
    r = subprocess.run([LL + "llvm-cxxfilt", "-_"] , input="\n".join(names), capture_output=True, text=True).stdout.split("\n")
    return dict(zip(names, r))
bin_ = nm(B)
rows = []
for c in ("phase_ast", "phase_parser", "engine", "draft_core", "phase_ai", "mtg_room", "mtg_ai"):
    f = max(glob.glob(f"{T}/build/*/*/out/lib{c}-*.rlib"), key=os.path.getmtime)
    s = nm(f); d = demangle(s)
    for k, n in s.items(): rows.append((c, d.get(k, k), n, k in bin_))
json.dump(rows, open(OUT, "w"))
for c in dict.fromkeys(r[0] for r in rows):
    a = sum(r[2] for r in rows if r[0] == c); u = sum(r[2] for r in rows if r[0] == c and r[3])
    print(f"{c:13} compiled {a / 1e6:6.1f} MB, in the program {u / 1e6:6.1f} MB, dropped {(a - u) / 1e6:6.1f} MB ({100 * (a - u) / max(a, 1):.0f}%)")
print(f"program: {sum(bin_.values()) / 1e6:.1f} MB")
