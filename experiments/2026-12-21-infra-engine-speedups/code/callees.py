"""For every function one side changed: did the other side change it too, and which of the
functions it calls did the other side change?
Usage: callees.py REPO BASE MINE UPSTREAM
Functions are found by name and indentation, test modules left out."""
import re, subprocess, sys, collections
repo, base, mine, up = sys.argv[1:]
def git(*a): return subprocess.run(["git", "-C", repo, *a], capture_output=True, text=True, check=True).stdout
def changed(a, b): return [f for f in git("diff", "--name-only", a, b, "--", "crates").split() if f.endswith(".rs")]
SIG = re.compile(r"^(\s*)(?:pub(?:\([a-z:_ ]+\))? )?(?:const )?(?:async )?(?:unsafe )?fn (\w+)")
def functions(src):
    lines = src.split("\n")
    cut = next((i for i, l in enumerate(lines) if re.match(r"^#\[cfg\((all\()?test", l) and i + 1 < len(lines) and re.match(r"^\s*(pub(\(crate\))? )?mod ", lines[i + 1])), len(lines))
    out, i = collections.defaultdict(list), 0
    lines = lines[:cut]
    for i, l in enumerate(lines):
        m = SIG.match(l)
        if not m: continue
        for j in range(i, len(lines)):
            if lines[j] == m.group(1) + "}" or (j == i and lines[j].rstrip().endswith("}")) or lines[j].rstrip().endswith(";") and lines[j].startswith(m.group(1)) and not lines[j].startswith(m.group(1) + " ") and j > i:
                out[m.group(2)].append("\n".join(lines[i:j + 1])); break
    return out
def show(rev, f):
    r = subprocess.run(["git", "-C", repo, "show", f"{rev}:{f}"], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ""
def moved(a, b):
    """{(file, function): (old bodies, new bodies)} for the functions that differ."""
    out = {}
    for f in changed(a, b):
        if "/tests" in f or f.endswith("_tests.rs") or f.endswith("/tests.rs"): continue
        x, y = functions(show(a, f)), functions(show(b, f))
        for n in set(x) | set(y):
            if x.get(n) != y.get(n): out[(f, n)] = (x.get(n), y.get(n))
    return out
M, U = moved(base, mine), moved(base, up)
names = collections.defaultdict(list)
for f, n in U: names[n].append(f)
print(len(M), "functions changed by mine;", len(U), "by upstream")
for (f, n), (old, new) in sorted(M.items()):
    body = "\n".join(new or old)
    calls = set(re.findall(r"\b(\w+)\s*(?:::<[^>]*>)?\(", body)) - {n}
    hit = sorted(c for c in calls if c in names and len(c) > 3)
    both = "  ** upstream changed it too" if (f, n) in U else ""
    print(f"{f.split('/src/')[-1]}::{n} {'new' if not old else 'gone' if not new else ''}{both}")
    for c in hit: print("     calls", c, "->", ", ".join(x.split("/src/")[-1] for x in names[c][:4]), f"(+{len(names[c]) - 4})" if len(names[c]) > 4 else "")
