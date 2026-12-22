"""callees.py, with test modules left out one by one: a `#[cfg(test)] mod x;` or an inline test module in the middle of a
file no longer hides what comes after it, and a changed function is found by its first line, body and all.
Usage: callees2.py REPO BASE MINE UPSTREAM [OLD_OUTPUT]     with OLD_OUTPUT: only what callees.py had not listed"""
import re, sys
src = open(__file__.replace("callees2.py", "callees.py")).read()
a, b = src.index("def functions(src):"), src.index("def show(rev, f):")
ns = {}
new = '''def functions(src):
    lines, keep, i = src.split("\\n"), [], 0
    while i < len(lines):  # leave out every inline test module
        if re.match(r"^#\\[cfg\\((all\\()?test", lines[i]) and i + 1 < len(lines) and re.match(r"^(pub(\\(crate\\))? )?mod \\w+ \\{", lines[i + 1]):
            while i < len(lines) and lines[i] != "}": i += 1
        else: keep.append(lines[i])
        i += 1
    lines, out = keep, collections.defaultdict(list)
    for i, l in enumerate(lines):
        m = SIG.match(l)
        if not m: continue
        for j in range(i, len(lines)):
            if lines[j] == m.group(1) + "}" or (j == i and lines[j].rstrip().endswith("}")) or (lines[j].rstrip().endswith(";") and "{" not in "".join(lines[i:j + 1])):
                out[m.group(2)].append("\\n".join(lines[i:j + 1])); break
    return out
'''
src = src[:a] + new + src[b:]
old = sys.argv.pop(5) if len(sys.argv) > 5 else None
import io, contextlib
buf = io.StringIO()
with contextlib.redirect_stdout(buf):
    exec(compile(src, "callees", "exec"), {"__name__": "x"})
text = buf.getvalue()
if not old:
    print(text, end="")
else:
    # blocks: a function and the changed functions it calls
    def blocks(t):
        d, k = {}, None
        for l in t.splitlines()[1:]:
            if l.startswith("     calls"): d[k].append(l)
            else: k = l; d[k] = []
        return d
    x, y = blocks(open(old).read()), blocks(text)
    print(text.splitlines()[0], "| before:", open(old).readline().strip())
    seen = {c for v in x.values() for c in v}
    for k, v in y.items():
        more = [c for c in v if c not in seen]
        if k not in x or more:
            print(("NEW  " if k not in x else "     ") + k)
            for c in more: print(c); seen.add(c)
