"""OLD against NEW after a cast was cancelled with paying begun: moves offered (issue), the net's inputs (offered), the seat's view and the whole state,
both without screen fields. usage: after_cancel.py LOG:GAME ...   One line per game, then every line that differs."""
import os, subprocess, sys
from pathlib import Path
E = Path(__file__).resolve().parent; B = os.environ.get("BIN", "bin-dump")
def run(b, log, g):
    f = E / f"diff/ac-{b}-{log}-{g}"; subprocess.run([sys.executable, str(E / "one.py"), b, log, g, str(f), "--hash", "2", "--steps", "0"], env={**os.environ, "BIN": B}, check=True)
    return f.read_text(errors="replace").splitlines()
n = [0] * 5
for x in sys.argv[1:]:
    log, g = x.split(":"); o, w = run("old", log, g), run("new", log, g)
    last, pay, ends = None, 0, []
    for i, l in enumerate(o):
        if not l.startswith("issue"): continue
        head, acts = l.split(" || ", 1); kind = head.split(" n=")[1].split(" ", 1)[1]
        if kind.startswith("Priority"):
            if pay > 1 and last == (kind, acts): ends.append(i)
            last, pay = (kind, acts), 0
        elif "CancelCast" in acts: pay += kind.startswith("ManaPayment")
    d = [i for i in range(max(len(o), len(w))) if i >= len(o) or i >= len(w) or o[i] != w[i]]
    after = [i for i in d if ends and i >= ends[0]]; dur = [i for i in d if i not in after]
    c = [sum(l.startswith(k) for l in o[ends[0]:]) if ends else 0 for k in ("issue", "offered", "view")]
    n = [a + b for a, b in zip(n, (len(ends), *c, len(after)))]
    print(f"{log} #{g}: cancels at lines {ends} of {len(o)}; after the first: {c[0]} lists of moves with states, {c[1]} inputs, {c[2]} views; lines that differ after it: {len(after)}, before it: {len(dur)}")
    for i in d[:6]: print("   ", i, "old", o[i].split(" || ")[0][:150] if i < len(o) else "-", "| new", w[i].split(" || ")[0][:60] if i < len(w) else "-")
print("cancels, lists, inputs, views after them, differences after them:", n)
