"""usage: names.py FILE   share of all samples spent copying lists of strings directly inside a copy of the game state"""
import sys
src = open("/private/tmp/claude-501/s/742755005323/scratchpad/engine/rest.py").read()
sys.argv = ["rest.py", sys.argv[1], "0"]
ns = {}
exec(src, ns)
kept = 0
def rec(node, parent):
    global kept
    if "Vec<string::String> as clone::Clone>::clone" in node[0] and "<GameState as clone::Clone>::clone" in parent:
        kept += node[1]
        return
    for k in node[2]:
        rec(k, node[0])
for t in ns["out"]:
    rec(t, "")
print(f"{100 * kept / ns['total']:.1f}% of all samples")
