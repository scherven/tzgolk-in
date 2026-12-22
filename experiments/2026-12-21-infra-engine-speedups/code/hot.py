"""OLD against NEW, function by function, from prof.py's samples. All numbers in % of OLD's time per game: NEW's shares are scaled by NEW/OLD cycles
of the same set in step E (self-play, mode 1). usage: hot.py [N] [SUBSTR]
Inclusive: a stack counts once for each function on it. Groups: a stack counts for the topmost of the commits' hot spots on it."""
import collections, json, os, re, statistics as st, subprocess, sys
from pathlib import Path
E = Path(__file__).resolve().parent; sys.setrecursionlimit(20000)
FILT = next(p for p in ("/opt/homebrew/opt/llvm@23/bin/llvm-cxxfilt", "/opt/homebrew/opt/llvm/bin/llvm-cxxfilt") if os.path.exists(p))
pat = re.compile(r"^([ +!:|]*)(\d+) (.*?)  \(in ([^)]*)\)")
R = [json.loads(l) for l in open(E / "timing/E.jsonl")]
def ratio(s):
    v = collections.defaultdict(list)
    for r in R:
        if r["work"].startswith(f"self-play, mode 1: {s} "): v[r["arm"].split()[0], r["work"]].append(r["cyc"])
    base = {a: st.median(r["cyc"] for r in R if r["work"] == "start-up" and r["arm"] == a) for a in ("old", "new")}
    w = [k for a, k in v if a == "old" and not (s == "FDN" and k.endswith("seed 1"))]  # without the game that loops
    return st.fmean((st.fmean(v["new", k]) - base["new"]) / (st.fmean(v["old", k]) - base["old"]) for k in w)
def short(s):
    s = re.sub(r"\s*\+ \d+.*", "", s); s = re.sub(r"\[[0-9a-f]{12,}\]", "", s)
    return s.replace("alloc::", "").replace("core::", "").replace("phase_engine::", "").replace("engine::", "")[:230]
def load(f):
    t = subprocess.run([FILT], stdin=open(f, errors="replace"), capture_output=True, text=True, errors="replace").stdout.split("\n")
    a = next(i for i, l in enumerate(t) if l.startswith("Call graph:")); b = next(i for i, l in enumerate(t) if l.startswith("Total number in stack"))
    root = ["", 0, []]; stack = [(-1, root)]
    for l in t[a + 1:b]:
        m = pat.match(l)
        if not m: continue
        n = [short(m[3]), int(m[2]), []]
        while stack[-1][0] >= len(m[1]): stack.pop()
        stack[-1][1][2].append(n); stack.append((len(m[1]), n))
    return root
GROUPS = [("pay 9108e042f6", ["auto_tap_probe", "spell_has_legal_targets_with_probe", "payment_plan"]), ("keywords dd841e97cb", ["effective_off_zone_keyword"]),
          ("object map 3076ab5cd3", ["visibility::hide_card", "object_map", "hamt::Iter<(types::identifiers::ObjectId", "ObjectId, rcs::arc::Arc<game::game_object::GameObject>"]),
          ("undisplayed a8696ef75f", ["derive_display_state"]), ("costs 8b22becc63", ["costs::can_pay"]), ("trigger sources 93c4a9af7f", ["trigger_source_context_for_latch"]),
          ("activations c7d4d3b3b7", ["activated_ability_definitions"]), ("turn ledgers a529aaebcb", ["ZoneChangeRecord>", "shared_rows"]),
          ("land mana 7d0f60c181", ["mana_sources::land_mana_options", "mana_sources::scan_mana_abilities", "could_produce::"]), ("type names 06179ac7ce", ["<vec::Vec<string::String> as clone::Clone>::clone"]),
          ("rest: copying the state", ["<types::game_state::GameState as clone::Clone>::clone"]), ("rest: freeing the state", ["drop_glue::<types::game_state::GameState>"]),
          ("rest: copying a card", ["<game::game_object::GameObject as clone::Clone>::clone"]), ("rest: view for the seat", ["filter_state_for_scope"]), ("rest: layers", ["layers::flush_layers", "layers::evaluate_all_layers"]),
          ("rest: collecting triggers", ["collect_pending_triggers"]), ("rest: listing plays", ["AiDecisionContract>::issue"]), ("rest: start of a game", ["Game>::reset", "Game>::new", "mtg_room::", "deck_loading::"]), ("rest: applying", ["apply_ai_action_proposal"]), ("rest: our encoder and net", ["mtg_ai::play::PlayDecision", "mtg_ai::encode", "selfplay::net", "Net>"])]
def tops(n, out):
    for c in n[2]:
        (out.append(c) if "selfplay" in c[0] and "runner" in c[0] else tops(c, out))
def count(root):
    out = []; tops(root, out); inc, self_, grp = (collections.Counter() for _ in range(3)); total = sum(c[1] for c in out)
    def walk(n, seen, g):
        name, k, kids = n; mine = k - sum(c[1] for c in kids)
        if g is None or g.startswith("rest"):
            h = next((t for t, keys in GROUPS if any(x in name for x in keys)), None)
            if h and (g is None or not h.startswith("rest") or g in ("rest: listing plays", "rest: applying")): g = h
        self_[name] += mine; grp[g or "everything else"] += mine
        if name not in seen: inc[name] += k; seen = seen | {name}
        for c in kids: walk(c, seen, g)
    for c in out: walk(c, frozenset(), None)
    f = 100 / total
    return total, *({k: v * f for k, v in x.items()} for x in (inc, self_, grp))
D = {}
for s in ("FDN", "DSK", "KTK"):
    q = ratio(s); D[s] = (q, count(load(E / f"prof/old-{s}.txt")), count(load(E / f"prof/new-{s}.txt")))
    print(s, f"new/old {q:.3f}; samples old {D[s][1][0]}, new {D[s][2][0]}")
def mean(i, k, arm): return st.fmean(D[s][1 + arm][i].get(k, 0) * (D[s][0] if arm else 1) for s in D)
def table(i, title, n, sub=""):
    print("\n" + title); keys = {k for s in D for a in (1, 2) for k in D[s][a][i] if sub in k}
    for k in sorted(keys, key=lambda k: mean(i, k, 1) - mean(i, k, 0))[:n]: print(f"{mean(i, k, 0):6.1f} -> {mean(i, k, 1):5.1f}  saved {mean(i, k, 0) - mean(i, k, 1):5.1f}   {k}")
N = int(sys.argv[1]) if len(sys.argv) > 1 else 45; sub = sys.argv[2] if len(sys.argv) > 2 else ""
table(3, "by commit (topmost hot spot on the stack), % of OLD's time", 20)
table(1, "inclusive, largest savings", N, sub); table(2, "self, largest savings", N // 2, sub)
print("\nNEW now, inclusive, % of NEW's own time"); ks = {k for s in D for k in D[s][2][1] if sub in k}
for k in sorted(ks, key=lambda k: -st.fmean(D[s][2][1].get(k, 0) for s in D))[:N]: print(f"{st.fmean(D[s][2][1].get(k, 0) for s in D):5.1f}  self {st.fmean(D[s][2][2].get(k, 0) for s in D):4.1f}  {k}")
