"""Whose serde code is it: by crate that compiled it, type module and format. All copies / one copy per name / still in the program."""
import json, re, collections, sys
rows = json.load(open(sys.argv[1]))   # crate, demangled name, bytes over all copies of that symbol in the crate, in program
G = collections.defaultdict(lambda: [0, 0, 0]); T = collections.defaultdict(lambda: [0, 0, 0])
def way(s): return "De" if re.search(r"[dD]eserialize|serde(_core)?::de::|Visitor|visit_|serde_ignored", s) else "Ser" if re.search(r"[sS]erialize|serde(_core)?::ser::", s) else None
OWN = re.compile(r"(phase_ast|phase_parser|engine|draft_core|phase_ai|mtg_room|mtg_ai)::([a-z_0-9]+)::([a-z_0-9]+)(?:::[a-z_0-9]+)*::([A-Z]\w+)")
def fmt(s):
    for k, p in (("Value", r"serde_json::value"), ("Content", r"Content(Ref)?Deserializer|content::"), ("toml", "toml"), ("ignored", "serde_ignored"), ("json text", r"serde_json::(de|ser|read)")):
        if re.search(p, s): return k
    return "other"
for c, s, n, used in rows:
    w = way(s)
    if not w: continue
    m = OWN.search(s); g = f"{m[1]}::{m[2]}::{m[3]}" if m else "(no phase type in the name)"
    for D, k in ((G, (w, c, g)), (T, (w, c, fmt(s)))): D[k][0] += n; D[k][1] += n * used; D[k][2] += 1
for w in ("De", "Ser"):
    print(f"\n{w}: by format: compiled MB, of it in the program"); [print(f"   {c:12} {f:10} {a / 1e6:6.1f} {b / 1e6:6.1f}") for (x, c, f), (a, b, k) in sorted(T.items(), key=lambda t: -t[1][0]) if x == w and a > 4e5]
    print(f"{w}: by type module"); [print(f"   {c:12} {g:44} {a / 1e6:6.1f} {b / 1e6:6.1f}") for (x, c, g), (a, b, k) in sorted(G.items(), key=lambda t: -t[1][0])[:44] if x == w and a > 4e5]
