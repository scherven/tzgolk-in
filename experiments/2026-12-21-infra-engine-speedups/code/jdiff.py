"""Which fields differ between dumped states of one game. usage: jdiff.py DIR   (DIR/{old,new}{1..6}/N.json)"""
import collections, json, sys
from pathlib import Path
D = Path(sys.argv[1]); runs = sorted(p for p in D.iterdir() if p.is_dir())
def walk(a, b, path, out):
    if type(a) != type(b): out.append((path, a, b))
    elif isinstance(a, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b: out.append((path + [k], a.get(k, "<absent>"), b.get(k, "<absent>")))
            else: walk(a[k], b[k], path + [k], out)
    elif isinstance(a, list):
        if len(a) != len(b): out.append((path + ["len"], len(a), len(b)))
        for i, (x, y) in enumerate(zip(a, b)): walk(x, y, path + [i], out)
    elif a != b: out.append((path, a, b))
for n in sorted({f.stem for r in runs for f in r.glob("*.json")}, key=int):
    v = collections.defaultdict(list)
    for r in runs: v[(r / f"{n}.json").read_text()].append(r.name)
    print(f"\n== {D.name} issue {n}: {len(v)} variants {list(v.values())}")
    k = list(v)
    for o in k[1:]:
        out = []; walk(json.loads(k[0]), json.loads(o), [], out); tops = collections.Counter(str(p[0]) for p, _, _ in out)
        print("  fields:", dict(tops))
        for p, x, y in out[:14]: print("   ", "/".join(map(str, p)), "|", json.dumps(x)[:150], "|", json.dumps(y)[:150])
