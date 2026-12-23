"""Copies the logs of the reader's tests into results/, without the games and decks some of them print:
  python3 collect.py OUT_DIR LOG..."""
import os, re, sys
out = sys.argv[1]
os.makedirs(out, exist_ok=True)
for p in sys.argv[2:]:
    keep = [l for l in open(p, errors="replace") if '"sides"' not in l and '"deck"' not in l and len(l) < 6000 and not l.startswith(("phase {", "here  {", "->")) and not re.match(r" {5,}[^\d ]", l)]
    name = os.path.basename(p)
    open(os.path.join(out, name), "w").writelines(keep)
    print(name, sum(map(len, keep)))
