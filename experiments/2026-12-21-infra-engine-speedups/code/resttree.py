"""usage: resttree.py FILE ROOT [MINP] [DEPTH]    the call tree below ROOT with my changes' savings cut out (percent of the rest)"""
import sys
src = open("/private/tmp/claude-501/s/742755005323/scratchpad/engine/rest.py").read()
FILE, ROOT = sys.argv[1], sys.argv[2]
minp = float(sys.argv[3]) if len(sys.argv) > 3 else 1.0
depth = int(sys.argv[4]) if len(sys.argv) > 4 else 6
sys.argv = ["rest.py", FILE, "0"]
ns = {}
exec(src, ns)
kept, scale = ns["kept"], ns["scale"]
def weigh(node, f):
    name, n, kids = node
    f2 = f * scale(name)
    ks = [weigh(k, f2) for k in kids]
    s = (n - sum(k[1] for k in kids)) * f2
    return (name, s + sum(k[1] for k in ks), ks, s)
def find(node, out):
    if ROOT in node[0]:
        out.append(node)
        return
    for k in node[2]:
        find(k, out)
def merge(nodes):
    d = {}
    for n in nodes:
        e = d.setdefault(n[0], [0, [], 0])
        e[0] += n[1]; e[1] += n[2]; e[2] += n[3]
    return d
def show(nodes, ind):
    for k, (w, ch, s) in sorted(merge(nodes).items(), key=lambda x: -x[1][0]):
        if 100 * w / kept < minp:
            continue
        print(f"{'  ' * ind}{100 * w / kept:5.1f} {k[:120]}" + (f"  [self {100 * s / kept:.1f}]" if 100 * s / kept >= 0.3 else ""))
        if ind < depth:
            show(ch, ind + 1)
out = []
for t in ns["out"]:
    find(weigh(t, 1.0), out)
show(out, 0)
