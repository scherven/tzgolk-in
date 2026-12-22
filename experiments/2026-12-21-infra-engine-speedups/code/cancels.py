"""How often a logged game cancels a cast, and how often after something was tapped for it (then phase's undo list is applied).
A cancel is recognised: Priority with list L, then prompts that offer CancelCast, then the same player's Priority with exactly L again."""
import os, re, subprocess, sys, collections
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
E = Path(__file__).resolve().parent; (E / "diff/c").mkdir(exist_ok=True)
def one(x):
    log, g = x; f = E / f"diff/c/{log}-{g}"
    subprocess.run([sys.executable, str(E / "one.py"), "old", log, str(g), str(f), "--hash", "1", "--steps", "0"], env={**os.environ, "BIN": "bin-checked"})
    I = [l.split(" || ", 1) for l in f.read_text(errors="replace").splitlines() if l.startswith("issue") and " || " in l]; f.unlink()
    c = collections.Counter(casts=0); last = None; pay = 0; prompts = 0
    for head, acts in I:
        kind = head.split(" n=")[1].split(" ", 1)[1]
        if kind.startswith("Priority"):
            if prompts:
                c["casts with a prompt"] += 1
                if last == (kind, acts): c["cancelled"] += 1; c["cancelled after paying began"] += pay > 1
            last, pay, prompts = (kind, acts), 0, 0
        elif "CancelCast" in acts: prompts += 1; pay += kind.startswith("ManaPayment")
        else: prompts += 0
    return log, g, c
tot = collections.defaultdict(collections.Counter); ex = []
with ThreadPoolExecutor(2) as p:
    for log, g, c in p.map(one, [(l, g) for l in sys.argv[1].split(",") for g in range(int(sys.argv[2]))]):
        tot[log] += c
        if c["cancelled after paying began"]: ex.append((log, g))
for l, c in tot.items(): print(l, dict(c))
print("games with a cancel after paying began:", ex[:20])
