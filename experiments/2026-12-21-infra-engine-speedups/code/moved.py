"""Names of the functions of some files that differ between two revisions, tests left out.
Usage: moved.py REPO A B FILE..."""
import sys
sys.argv, args = [sys.argv[0], sys.argv[1], sys.argv[2], sys.argv[2], sys.argv[3]], sys.argv[1:]
import re, subprocess
src = open(__file__.replace("moved.py", "callees.py")).read().split("M, U =")[0]
exec(src)
a, b = args[1], args[2]
for f in args[3:]:
    p = f if f.startswith("crates/") else "crates/engine/src/" + f
    x, y = functions(show(a, p)), functions(show(b, p))
    print(f, len(x), "->", len(y), "functions; differ:")
    for n in sorted(set(x) | set(y)):
        if x.get(n) != y.get(n): print("   ", n, "new" if n not in x else "gone" if n not in y else "")
