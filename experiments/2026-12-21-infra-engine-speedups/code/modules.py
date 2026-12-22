"""unused-new.json by kind of code, by source module of the subject, and the largest generic families. usage: modules.py JSON"""
import collections, json, re, sys
rows = json.load(open(sys.argv[1]))
def kind(s):
    if re.search(r"serde_ignored", s): return "serde_ignored"
    if re.search(r"[dD]eserialize|serde(_core)?::de::|Visitor|visit_", s): return "Deserialize"
    if re.search(r"[sS]erialize|serde(_core)?::ser::", s): return "Serialize"
    if re.search(r"drop_glue|drop_in_place|ops::drop::Drop", s): return "drop"
    if re.search(r"clone::Clone|to_vec|::clone\b", s): return "Clone"
    if re.search(r"cmp::(PartialEq|PartialOrd|Ord|Eq)|hash::Hash|SlicePartialEq|SpecPartialEq", s): return "cmp/hash"
    if re.search(r"fmt::(Debug|Display|Write)", s): return "Debug"
    return "logic"
MOD = re.compile(r"\b(phase_ast|phase_parser|engine|draft_core|phase_ai|mtg_room|mtg_ai)((?:::[a-z_0-9]+)*)")
def mod(s):
    m = MOD.search(s)
    if not m: return "(library)"
    p = [x for x in m[2].split("::") if x][:2]
    return "::".join([m[1]] + p)
k = collections.defaultdict(lambda: [0, 0]); md = collections.defaultdict(lambda: [0, 0]); tot = collections.Counter()
for c, s, n, used in rows:
    a = kind(s); k[(c, a)][0] += n; k[(c, a)][1] += n * (not used); tot[a] += n
    if a == "logic": md[(c, mod(s))][0] += n; md[(c, mod(s))][1] += n * (not used)
kinds = [x for x, _ in tot.most_common()]
print("compiled MB (dropped by the linker MB)"); print(f"{'':13}" + "".join(f"{x:>18}" for x in kinds))
for c in dict.fromkeys(r[0] for r in rows):
    print(f"{c:13}" + "".join(f"{k[(c, x)][0] / 1e6:9.1f} ({k[(c, x)][1] / 1e6:5.1f}) " for x in kinds))
print("\nlogic only, per module: compiled KB, dropped KB")
for (c, m), (a, b) in sorted(md.items(), key=lambda x: -x[1][0])[:60]: print(f"  {c:12} {m:48} {a / 1e3:7.0f} {b / 1e3:7.0f}")
f = collections.Counter(); cnt = collections.Counter()
for c, s, n, used in rows:
    if kind(s) in ("Deserialize", "Serialize", "serde_ignored"):
        m = re.search(r"serde_json::(?:de|ser|value|read)[\w:]*|serde_ignored[\w:]*|ContentDeserializer|ContentRefDeserializer|Compound|toml[\w:]*|crc|Sha\w+|\bWriter\b", s); f[(c, m[0] if m else "?")] += n; cnt[(c, m[0] if m else "?")] += 1
print("\nserde code by format"); [print(f"  {c:12} {m:50} {n / 1e6:6.1f} MB {cnt[(c, m)]:7}") for (c, m), n in f.most_common(25)]
