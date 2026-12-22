"""trainctl's run_format on fake run folders and on every real one (read only)."""
import ast, json, pathlib, tempfile
R = pathlib.Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
tree = ast.parse((R / "selfplay/tools/trainctl.py").read_text())
fns = [n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in ("run_format", "load_env")]
ns = {"json": json, "Path": pathlib.Path, "REPO": R}
exec(compile("from __future__ import annotations\n" + "\n".join(ast.unparse(f) for f in fns), "t", "exec"), ns)
d = pathlib.Path(tempfile.mkdtemp())
def case(name, env=None, game=None):
    p = d / name; p.mkdir()
    if env is not None: (p / "env.json").write_text(json.dumps(env))
    if game is not None: (p / "spec.json").write_text(json.dumps({"game": game}))
    try: return ns["run_format"](p)
    except RuntimeError as e: return "ERROR " + str(e)
assert case("a", {"MTG_FORMAT": "set:DSK"}, "mtg-play:set:DSK") == "set:DSK"
assert case("b", {}, "mtg-play:set:DSK") == "set:DSK"
assert case("c", {"MTG_FORMAT": "set:FDN"}, "mtg-play:set:DSK").startswith("ERROR")
assert case("d", {}).startswith("ERROR") and case("e").startswith("ERROR")
assert case("f", {"MTG_FORMAT": "cube:vintage:lists/v.txt:15"}, "mtg-draft:cube:vintage") == "cube:vintage:lists/v.txt:15"
assert case("g", {}, "mtg-draft:cube:vintage").startswith("ERROR")
assert case("h", {"MTG_FORMAT": "set:dsk"}, "mtg-play:set:DSK") == "set:dsk"
out = {}
for p in sorted((R / "mtg/data.nosync/runs").iterdir()):
    if (p / "spec.json").exists():
        try: out.setdefault(ns["run_format"](p), []).append(p.name)
        except RuntimeError as e: print("  ", e)
print("fake folders right; real runs:", {k: len(v) for k, v in out.items()})
