"""usage: updiff.py REV1 REV2 FILE [WIDTH]    the changes between two engine versions in crates/engine/src/FILE that matter:
hunks inside test modules are left out, and so are hunks that only turn a field into its getter or setter."""
import re, subprocess, sys
P = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf"
a, b, f = sys.argv[1:4]
width = int(sys.argv[4]) if len(sys.argv) > 4 else 170
git = lambda *x: subprocess.run(["git", "-C", P, *x], capture_output=True, text=True, check=True).stdout
path = f"crates/engine/src/{f}"
new = git("show", f"{b}:{path}").split("\n")
tests, start = [], None
for i, l in enumerate(new, 1):
    if start is None and l.startswith("#[cfg(test)]"):
        start = i
    elif start is not None and l == "}":
        tests.append((start, i)); start = None
    elif start is not None and i == start + 1 and not re.match(r"(pub(\([\w: ]+\))? )?mod |#\[|///|thread_local|struct|fn|use|pub|impl|const|static|enum", l):
        start = None
in_tests = lambda n: any(s <= n <= e for s, e in tests)
def norm(ls):
    t = "".join(ls)
    t = re.sub(r"\s+", "", t)
    t = re.sub(r"\((\w+)\)\.into\(\)", r"\1", t)
    t = re.sub(r"\.(\w+)\((?:crate::game::object_reads::)?Reader::\w+\)", r".\1", t)
    t = re.sub(r"\.(\w+)_mut\(\)", r".\1", t)
    t = re.sub(r"\.set_(\w+)\((.*?)\);", r".\1=\2;", t)
    return t.replace(",)", ")").replace("copiable_base_power", "base_power").replace("copiable_base_toughness", "base_toughness")
out, skipped, mech = [], 0, 0
for h in re.split(r"(?m)^(?=@@ )", git("diff", "-U4", a, b, "--", path))[1:]:
    m = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", h)
    n0, n = int(m[3]), int(m[4] or 1)
    ls = h.split("\n")[1:]
    changed = [n0 + sum(1 for x in ls[:i] if not x.startswith("-")) for i, x in enumerate(ls) if x[:1] in "+-" and x]
    if changed and all(in_tests(c) for c in changed):
        skipped += 1
        continue
    if norm([x[1:] for x in ls if x.startswith("-")]) == norm([x[1:] for x in ls if x.startswith("+")]):
        mech += 1
        continue
    out.append("\n".join(l[:width] for l in h.rstrip("\n").split("\n")))
print(f"{f}: {len(out)} hunks shown, {skipped} in tests, {mech} getter/setter only")
print("\n".join(out))
