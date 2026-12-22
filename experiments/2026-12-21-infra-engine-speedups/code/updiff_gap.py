"""Hunks that updiff.py took for test code but that aren't: a one-line `#[cfg(test)]` item (`mod x;`, `use ...;`) made it skip
up to the next closing brace. usage: updiff_gap.py REV1 REV2 [WIDTH]     over all of crates/*/src"""
import re, subprocess, sys
P = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf"
a, b = sys.argv[1:3]
width = int(sys.argv[3]) if len(sys.argv) > 3 else 150
git = lambda *x: subprocess.run(["git", "-C", P, *x], capture_output=True, text=True, check=True).stdout
src = open(__file__.replace("updiff_gap.py", "updiff.py")).read()
norm_src = src[src.index("def norm(ls):"):src.index("out, skipped, mech")]
exec(norm_src)

def old_rule(new):
    tests, start = [], None
    for i, l in enumerate(new, 1):
        if start is None and l.startswith("#[cfg(test)]"):
            start = i
        elif start is not None and l == "}":
            tests.append((start, i)); start = None
        elif start is not None and i == start + 1 and not re.match(r"(pub(\([\w: ]+\))? )?mod |#\[|///|thread_local|struct|fn|use|pub|impl|const|static|enum", l):
            start = None
    return tests

def new_rule(new):
    tests, i = [], 0
    while i < len(new):
        if re.match(r"#\[cfg\((all\()?(test|any\(test)", new[i]):
            s = i
            i += 1
            while i < len(new) and re.match(r"\s*(#\[|//|$)", new[i]):
                i += 1
            depth = 0
            while i < len(new):  # to the end of the item
                l = new[i]
                if l.startswith(("}", ")")) or (l.rstrip().endswith((";", "}")) and not l.startswith((" ", "\t")) and l.count("{") == l.count("}") and l.count("(") == l.count(")")):
                    break
                i += 1
            tests.append((s + 1, i + 1))
        i += 1
    return tests

files = [f for f in git("diff", "--name-only", a, b, "--", "crates").split() if f.endswith(".rs") and "/src/" in f and not f.endswith(("_tests.rs", "/tests.rs"))]
shown = 0
for f in files:
    r = subprocess.run(["git", "-C", P, "show", f"{b}:{f}"], capture_output=True, text=True)
    if r.returncode:
        continue
    new = r.stdout.split("\n")
    x, y = old_rule(new), new_rule(new)
    inside = lambda t, n: any(s <= n <= e for s, e in t)
    for h in re.split(r"(?m)^(?=@@ )", git("diff", "-U4", a, b, "--", f))[1:]:
        m = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", h)
        n0, ls = int(m[3]), h.split("\n")[1:]
        changed = [n0 + sum(1 for q in ls[:i] if not q.startswith("-")) for i, q in enumerate(ls) if q[:1] in "+-" and q]
        if changed and all(inside(x, c) for c in changed) and not all(inside(y, c) for c in changed):
            if norm([q[1:] for q in ls if q.startswith("-")]) == norm([q[1:] for q in ls if q.startswith("+")]):
                continue
            shown += 1
            print(f"### {f}")
            print("\n".join(l[:width] for l in h.rstrip("\n").split("\n")))
print(shown, "hunks in", len(files), "files")
