"""Print one function of a Rust file, or compare it between two files: fn.py NAME A [B]"""
import re, sys, difflib
def body(path, name):
    src = open(path).read().split("\n")
    for i, l in enumerate(src):
        if re.match(rf"\s*(pub(\([a-z:_ ]+\))? )?(const )?fn {name}\b", l):
            ind = re.match(r"\s*", l).group(0)
            for j in range(i, len(src)):
                if src[j] == ind + "}": return src[i:j + 1]
    return None
name, a = sys.argv[1], sys.argv[2]
x = body(a, name)
if len(sys.argv) < 4:
    print("\n".join(x or ["none"]))
else:
    y = body(sys.argv[3], name)
    if x is None or y is None: print(name, "missing in", a if x is None else sys.argv[3])
    elif x == y: print(name, "SAME", len(x), "lines")
    else: print("\n".join(difflib.unified_diff(x, y, "old", "new", lineterm="", n=3)))
