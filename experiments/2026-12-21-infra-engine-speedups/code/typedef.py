"""Compares struct and enum definitions between two revisions: typedef.py REPO A B NAME..."""
import re, subprocess, sys, difflib
repo, a, b, *names = sys.argv[1:]
def grep(rev, name):
    r = subprocess.run(["git", "-C", repo, "grep", "-n", "-E", rf"^\s*(pub(\([a-z]+\))? )?(struct|enum) {name}( |<|\{{|\()", rev, "--", "crates"], capture_output=True, text=True).stdout
    return [l.split(":", 3)[1:3] for l in r.splitlines()]
def body(rev, f, line):
    src = subprocess.run(["git", "-C", repo, "show", f"{rev}:{f}"], capture_output=True, text=True).stdout.split("\n")
    i = int(line) - 1; ind = re.match(r"\s*", src[i]).group(0); out = []
    for l in src[i:]:
        if not l.strip().startswith("//"): out.append(l)
        if l == ind + "}" or (l is src[i] and l.rstrip().endswith((";", "}"))): break
    return out
for n in names:
    x, y = grep(a, n), grep(b, n)
    for (fx, lx), (fy, ly) in zip(x, y):
        d = list(difflib.unified_diff(body(a, fx, lx), body(b, fy, ly), lineterm="", n=2))
        print(n, fx if fx == fy else f"{fx} -> {fy}", "same" if not d else "")
        for l in d[2:]: print("   ", l[:140])
    if len(x) != len(y): print(n, "found", x, y)
