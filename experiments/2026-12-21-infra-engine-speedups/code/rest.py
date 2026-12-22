"""What is left of a profile once the work my changes remove is cut out.
usage: rest.py FILE [N] [SUBSTR]     inclusive shares of the rest (topmost occurrence only)"""
import sys
from collections import Counter
sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad/engine")
sys.argv, argv = ["tree.py"], sys.argv
import importlib.util, io, contextlib
src = open("/private/tmp/claude-501/s/742755005323/scratchpad/engine/tree.py").read()
src = src[:src.index("\ndef busy")]
ns = {}
exec(src, ns)
root = ns["load"](argv[1])
CUT = {  # function -> share of it that stays
    "casting::auto_tap_probe": 0.2, "off_zone_characteristics::effective_off_zone_keyword": 0.15, "visibility::hide_card": 0.05,
    "im::nodes::hamt::Iter<(phase_ast::identifiers::ObjectId, rcs::arc::Arc<game_object::GameObject>)>": 0.05,
    "derived::derive_display_state": 0.1, "casting::activated_ability_definitions": 0.15, "Vector<ZoneChangeRecord>": 0.15,
    "triggers::trigger_source_context_for_latch": 0.5, "costs::can_pay": 0.3,
    "Node<(phase_ast::identifiers::ObjectId, rcs::arc::Arc<game_object::GameObject>)>>>::drop_slow": 0.1,
    "casting::spell_has_legal_targets_with_probe": 0.4,
}
names = ("PlayGame>::to_move_inner", "PlayGame>::apply_index", "replay_from", "collect")
total = kept = 0.0
incl, selft = Counter(), Counter()
def scale(name):
    for k, v in CUT.items():
        if k in name:
            return v
    return 1.0
def walk(node, f, seen):
    """returns kept samples below node"""
    name, n, kids = node
    f2 = f * scale(name)
    s = n - sum(k[1] for k in kids)
    got = s * f2
    new = name not in seen
    if new:
        seen = seen | {name}
    for k in kids:
        got += walk(k, f2, seen)
    selft[name] += s * f2
    if new:
        incl[name] += got
    return got
def tops(node, out):
    for c in node[2]:
        if "selfplay::runner::" in c[0]:
            out.append(c)
        else:
            tops(c, out)
out = []
tops(root, out)
total = sum(c[1] for c in out)
kept = sum(walk(c, 1.0, frozenset()) for c in out)
print(f"{total} samples, {kept:.0f} left ({100 * kept / total:.1f}%)")
n = int(argv[2]) if len(argv) > 2 else 60
sub = argv[3] if len(argv) > 3 else ""
for name, v in [x for x in incl.most_common() if sub in x[0]][:n]:
    print(f"{100 * v / kept:5.1f}% of the rest ({100 * v / total:4.1f}% of all)  self {100 * selft[name] / kept:4.1f}  {name[:140]}")
