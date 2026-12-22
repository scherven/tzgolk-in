"""Split the engine worktree's finished edits into a stack of changes, one commit each.
usage: stack.py save             (once) copy the worktree's files to stack/final, where all later edits are made
       stack.py list             every hunk with its change
       stack.py show LABEL       the diff a change adds on top of the ones before it
       stack.py put LABEL        write the worktree's files as they are after change LABEL
Hunks come from `git diff -U0` between HEAD-at-start (BASE) and the saved files."""
import os, re, subprocess, sys
WT = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/"
S = "/private/tmp/claude-501/s/742755005323/scratchpad/engine/stack/"
BASE = "996879e820"
ORDER = ["pay", "keywords", "store", "types", "contexts", "display", "activations", "unaffordable", "rows", "fixed_mana"]
E = "crates/engine/src/"
WHOLE = {  # files with one change
    "game/casting_costs.rs": "pay", "game/off_zone_characteristics.rs": "keywords", "game/replacement.rs": "keywords",
    "types/object_map.rs": "store", "game/deck_loading.rs": "types",
    "game/effects/choose.rs": "types", "game/effects/token.rs": "types", "game/effects/token_copy.rs": "types", "game/filter.rs": "types",
    "game/layers.rs": "types", "game/game_object.rs": "contexts",
    "game/derived.rs": "display", "game/public_state.rs": "display", "game/engine.rs": "display", "ai_support/context.rs": "display",
    "game/costs.rs": "unaffordable", "types/shared_rows.rs": "rows", "types/mod.rs": "rows", "game/zones.rs": "rows",
}
# files with several: (text that a hunk's old or new lines contain) -> change, first match wins; the last entry is the default
MIXED = {
    "ai_support/candidates.rs": [("nonmana_activation_indices", "activations"), ("", "pay")],
    "ai_support/mod.rs": [("activated_ability_indices_where", "activations"), ("", "display")],
    "game/casting.rs": [("runtime_granted_abilities", "activations"), ("", "pay")],
    "game/triggers.rs": [("trigger_source_snapshot", "contexts"), ("source_context", "contexts"), ("record.combat_status", "contexts"), ("couples_to_a_mana_tap", "contexts"),
                         ("", "keywords")],
    "game/mana_sources.rs": [("SourceRow", "fixed_mana"), ("derive(Debug, PartialEq)", "fixed_mana"), ("fixed_mana_only", "fixed_mana"), ("emit_resolved_source_rows", "fixed_mana"), ("adds_one_color", "fixed_mana"), ("adds_at_most_one_fixed_color", "fixed_mana"), ("", "contexts")],
    "types/game_state.rs": [("SharedRows", "rows"), ("reature", "types"), ("", "types")],
    "game/visibility.rs": [("zone_changes_this_turn", "rows"), ("sacrificed_permanents_this_turn", "rows"), ("public_zone_change_record_needs_redaction", "rows"),
                           ("hidden_zone_change", "rows"), ("", "store")],
}

def git(*a):
    return subprocess.run(["git", "-C", WT, *a], check=True, capture_output=True, text=True).stdout

def files():
    out = git("diff", "--name-only", BASE).split() + [l[3:] for l in git("status", "--short").splitlines() if l.startswith("?? ") and l.endswith(".rs")]
    return sorted(set(out))

def base_lines(path):
    r = subprocess.run(["git", "-C", WT, "show", f"{BASE}:{path}"], capture_output=True, text=True)
    return r.stdout.splitlines(keepends=True) if r.returncode == 0 else []

def hunks(path):
    """[(old start index, old lines, new lines, label)] from the base file to the saved one"""
    b = f"{S}base.tmp"
    open(b, "w").write("".join(base_lines(path)))
    d = subprocess.run(["git", "diff", "--no-index", "--no-color", "-U0", b, S + "final/" + path], capture_output=True, text=True).stdout
    out = []
    for h in re.split(r"(?m)^(?=@@ )", d)[1:]:
        head, _, body = h.partition("\n")
        m = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", head)
        a, n = int(m[1]), int(m[2] or 1)
        lines = body.splitlines(keepends=True)
        old = [l[1:] for l in lines if l.startswith("-")]
        new = [l[1:] for l in lines if l.startswith("+")]
        assert len(old) == n and len(new) == int(m[4] or 1), (path, head)
        start = a if n == 0 else a - 1
        short = path.removeprefix(E)
        if short in WHOLE:
            label = WHOLE[short]
        else:
            text = "".join(old + new)
            label = next(l for k, l in MIXED[short] if k in text)
        out.append((start, old, new, label))
    return out

def at_stage(path, label):
    k = ORDER.index(label)
    lines = base_lines(path)
    for start, old, new, l in sorted(hunks(path), key=lambda h: -h[0]):
        if ORDER.index(l) <= k:
            assert lines[start:start + len(old)] == old, (path, start)
            lines[start:start + len(old)] = new
    text = "".join(lines)
    if path.endswith("game/casting.rs") and k < ORDER.index("unaffordable") and k >= 0:
        a = text.index("/// CR 601.2g-h + CR 602.2b: whether automatic payment can't cover the mana that\n")
        b = text.index("/// CR 601.2g-h: whether automatic payment covers `cost`, answered by making the\n")
        text = text[:a] + text[b:]
        old = '''/// Whether every payment answered by [`auto_tap_verdict_from_plan`] or
/// [`activation_mana_leg_is_unpayable`] is also made on a copy of the state and
/// the two answers compared (`PHASE_PAYMENT_PLAN_AUDIT` in the environment).
pub(super) fn payment_plan_audited() -> bool {
'''
        assert text.count(old) == 1
        text = text.replace(old, '''/// Whether every payment answered by [`auto_tap_verdict_from_plan`] is also
/// made on a copy of the state and the two answers compared
/// (`PHASE_PAYMENT_PLAN_AUDIT` in the environment).
fn payment_plan_audited() -> bool {
''')
    return text

def main():
    cmd = sys.argv[1]
    if cmd == "save":
        if os.path.exists(S + "final"):
            sys.exit("stack/final exists and is where the edits are made now: not overwriting it")
        for f in files():
            p = S + "final/" + f
            os.makedirs(os.path.dirname(p), exist_ok=True)
            open(p, "w").write(open(WT + f).read())
        print(len(files()), "files saved")
        return
    saved = sorted(os.path.relpath(os.path.join(d, x), S + "final") for d, _, fs in os.walk(S + "final") for x in fs)
    if cmd == "list":
        for f in saved:
            for start, old, new, l in hunks(f):
                print(f"{l:13} {f.removeprefix(E):38} {start + 1:6} -{len(old):<4} +{len(new):<4} {(new or old)[0].strip()[:80]}")
    elif cmd in ("show", "put"):
        label = sys.argv[2]
        k = ORDER.index(label)
        for f in saved:
            now = at_stage(f, label)
            if cmd == "put":
                if not now and not base_lines(f):
                    if os.path.exists(WT + f):
                        os.remove(WT + f)
                    continue
                if not os.path.exists(WT + f) or open(WT + f).read() != now:
                    open(WT + f, "w").write(now)
                    print("wrote", f)
            else:
                before = at_stage(f, ORDER[k - 1]) if k else "".join(base_lines(f))
                if before != now:
                    open(S + "a.tmp", "w").write(before)
                    open(S + "b.tmp", "w").write(now)
                    d = subprocess.run(["git", "diff", "--no-index", "--no-color", S + "a.tmp", S + "b.tmp"], capture_output=True, text=True).stdout
                    print(f"=== {f}\n" + "\n".join(d.splitlines()[4:]))
        if label == ORDER[-1] and cmd == "put":
            for f in saved:
                assert open(WT + f).read() == open(S + "final/" + f).read(), f
            print("equal to the saved version")

main()
