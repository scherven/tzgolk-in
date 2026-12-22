"""What each source cut could remove from the ENGINE crate: MB now (256 units) and MB with one copy per symbol. usage: features.py TARGET/iter"""
import collections, glob, os, re, subprocess, sys
f = max(glob.glob(sys.argv[1] + "/build/*/*/out/libengine-*.rlib"), key=os.path.getmtime)
inst = collections.defaultdict(list); prev = None
for l in subprocess.run(["nm", "-n", "-s", "__TEXT", "__text", f], capture_output=True, text=True, errors="replace").stdout.splitlines():
    p = l.split(None, 2)
    if len(p) != 3 or not re.fullmatch(r"[0-9a-f]{16}", p[0]): prev = None; continue
    if p[2].startswith(("ltmp", "l_", "L")): continue
    a = int(p[0], 16)
    if prev and a >= prev[0]: inst[re.sub(r"\.llvm\.\d+$", "", prev[1])].append(a - prev[0])
    prev = (a, p[2])
n = list(inst); d = dict(zip(n, subprocess.run(["/opt/homebrew/opt/llvm@23/bin/llvm-cxxfilt", "-_"], input="\n".join(n), capture_output=True, text=True).stdout.split("\n")))
def way(s):
    if re.search(r"[dD]eserialize|serde(_core)?::de::|Visitor|visit_|serde_ignored", s): return "De"
    if re.search(r"[sS]erialize|serde(_core)?::ser::", s): return "Ser"
    if re.search(r"drop_glue|drop_in_place", s): return "drop"
    if re.search(r"clone::Clone|to_vec", s): return "Clone"
    if re.search(r"cmp::(PartialEq|PartialOrd|Ord|Eq)|hash::Hash|SlicePartialEq|SpecPartialEq", s): return "cmp"
    if re.search(r"fmt::(Debug|Display)", s): return "Debug"
    return "logic"
F = {
 "Deserialize, all": lambda s, w: w == "De",
 "  of game state, events, resolution, objects": lambda s, w: w == "De" and re.search(r"engine::(types::(game_state|events|resolution|proposed_event|resolved_commands|ability)|game::)", s),
 "  of player actions": lambda s, w: w == "De" and "engine::types::actions" in s,
 "  of card types (phase_ast)": lambda s, w: w == "De" and "phase_ast::" in s and not re.search(r"\bengine::", s),
 "Serialize, all": lambda s, w: w == "Ser",
 "  display-only filter": lambda s, w: w == "Ser" and "display_only" in s,
 "coverage.rs, gap_analysis.rs": lambda s, w: re.search(r"engine::game::(coverage|gap_analysis)", s),
 "analysis/ (rules use it)": lambda s, w: "engine::analysis::" in s and w not in ("Clone", "drop"),
 "interaction.rs, derived_views.rs (user interface)": lambda s, w: re.search(r"engine::game::(interaction|derived_views)", s) and w not in ("Clone", "drop"),
 "deck_validation.rs, bracket code": lambda s, w: re.search(r"engine::(game::(deck_validation|bracket)|database::(bracket|combo))", s),
 "Debug": lambda s, w: w == "Debug",
 "Clone": lambda s, w: w == "Clone", "comparisons": lambda s, w: w == "cmp", "drop": lambda s, w: w == "drop",
}
R = {k: [0, 0] for k in F}; A = [0, 0]
for m, v in inst.items():
    s = d[m]; w = way(s); A[0] += sum(v); A[1] += max(v)
    for k, g in F.items():
        if g(s, w): R[k][0] += sum(v); R[k][1] += max(v)
print(f"{'engine crate':52}{A[0] / 1e6:7.1f} MB{'':8}one copy {A[1] / 1e6:6.1f} MB")
for k, (a, b) in R.items(): print(f"{k:52}{a / 1e6:7.1f} {100 * a / A[0]:5.1f}%    {b / 1e6:14.1f} {100 * b / A[1]:5.1f}%")
