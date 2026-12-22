"""game_of / check_game without torch: the two functions are cut out of model.py and run on fake files."""
import ast, json, pathlib, sys, tempfile, types
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train/model.py"
tree = ast.parse(open(R).read())
body = [n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in ("game_of", "check_game")]
FAKE = {}
torch = types.SimpleNamespace(load=lambda p, **k: FAKE[str(p)])
class Open:
    def __init__(s, p, fw): s.p = p
    def __enter__(s): return s
    def __exit__(s, *a): pass
    def metadata(s): return FAKE[s.p]
sys.modules["safetensors"] = types.SimpleNamespace(safe_open=Open)
ns = {"torch": torch, "Path": pathlib.Path}
exec(compile("from __future__ import annotations\n" + "\n".join(ast.unparse(b) for b in body), "m", "exec"), ns)
d = pathlib.Path(tempfile.mkdtemp())
def put(name, v):
    p = d / name; p.parent.mkdir(parents=True, exist_ok=True); p.touch(); FAKE[str(p)] = v; return p
FDN, DSK = "mtg-play:set:FDN", "mtg-play:set:DSK"
def stops(path, game, said=None):
    try: ns["check_game"](path, game, said); return ""
    except SystemExit as e: return str(e)
new, net = put("a/state.pt", {"game": DSK}), put("a/n.safetensors", {"game": DSK})
assert not stops(new, DSK) and not stops(net, DSK)
assert "net_to_set" in stops(new, FDN) and "net_to_set" in stops(net, FDN)
assert stops(new, FDN, FDN), "--init-game must not overrule a file that names its game"
old = put("run/state.pt", {}); (d / "run/spec.json").write_text(json.dumps({"game": FDN}))
assert ns["game_of"](old) == FDN and stops(old, DSK)
exp = put("exp/state.pt", {}); put("exp/nets/r000.safetensors", {"game": "brass"})
assert ns["game_of"](exp) == "brass" and "net_to_set" not in stops(exp, FDN)
cp = put("inits/4p-b.state.pt", {}); put("inits/4p-b.safetensors", {"game": "brass"})
assert ns["game_of"](cp) == "brass"
frm = put("x/start.pt", {"from": {"state": str(old)}}); assert ns["game_of"](frm) == FDN
none = put("y/z.pt", {"from": {"state": "/gone/state.pt"}}); assert ns["game_of"](none) is None
assert "--init-game" in stops(none, DSK) and not stops(none, DSK, DSK) and stops(none, DSK, FDN)
print("game_of / check_game: 13 cases right")
