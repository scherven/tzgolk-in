"""usage: split.py FILE    what each engine commit is expected to save, alone and all together: its hot spot's share of the
unmodified engine's samples, times the part I expect to go (rest.py's CUT; the parts that stay are judgement, not measured)."""
import sys
src = open("/private/tmp/claude-501/s/742755005323/scratchpad/engine/rest.py").read()
FILE = sys.argv[1]
sys.argv = ["rest.py", FILE, "0"]
ns = {}
exec(src, ns)
CUT = dict(ns["CUT"])
GROUPS = {
    "9108e042f6 pay": ["casting::auto_tap_probe", "casting::spell_has_legal_targets_with_probe"],
    "dd841e97cb keywords": ["off_zone_characteristics::effective_off_zone_keyword"],
    "3076ab5cd3 object map": [k for k in CUT if "hamt::Iter" in k or "drop_slow" in k or "hide_card" in k],
    "93c4a9af7f trigger sources": ["triggers::trigger_source_context_for_latch"],
    "a8696ef75f undisplayed": ["derived::derive_display_state"],
    "c7d4d3b3b7 activations": ["casting::activated_ability_definitions"],
    "8b22becc63 costs": ["costs::can_pay"],
    "a529aaebcb turn ledgers": ["Vector<ZoneChangeRecord>"],
}
total = ns["total"]
def kept(cut):
    ns["CUT"].clear(); ns["CUT"].update(cut)
    return sum(ns["walk"](c, 1.0, frozenset()) for c in ns["out"])
for g, keys in GROUPS.items():
    hot = 100 * (total - kept({k: 0.0 for k in keys})) / total
    print(f"{g:28} hot spot {hot:5.1f}% of all samples, expected to save {100 * (total - kept({k: CUT[k] for k in keys})) / total:5.1f}%")
print(f"{'all together':28} expected to save {100 * (total - kept(CUT)) / total:.1f}% of {total} samples")
