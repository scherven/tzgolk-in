"""usage: restcallers.py FILE FUNCTION [DEPTH] [N]    who calls FUNCTION, with my changes' savings cut out (percent of the rest)"""
import sys
from collections import Counter
src = open("/private/tmp/claude-501/s/742755005323/scratchpad/engine/rest.py").read()
FILE, F = sys.argv[1], sys.argv[2]
depth = int(sys.argv[3]) if len(sys.argv) > 3 else 5
N = int(sys.argv[4]) if len(sys.argv) > 4 else 25
sys.argv = ["rest.py", FILE, "0"]
ns = {}
exec(src, ns)
kept, scale = ns["kept"], ns["scale"]
c = Counter()
def weigh(node, f):
    f2 = f * scale(node[0])
    s = (node[1] - sum(k[1] for k in node[2])) * f2
    return s + sum(weigh(k, f2) for k in node[2])
def rec(node, f, path):
    f2 = f * scale(node[0])
    if F in node[0]:
        c[" < ".join(x[:70] for x in path[::-1][:depth])] += weigh(node, f)
        return
    for k in node[2]:
        rec(k, f2, path + [node[0]])
for t in ns["out"]:
    rec(t, 1.0, [])
print(f"{F}: {100 * sum(c.values()) / kept:.1f}% of the rest")
for k, v in c.most_common(N):
    print(f"  {100 * v / kept:5.2f}  {k}")
