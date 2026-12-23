"""Positions of the rules tester (code/rules/generate.py) as `Position`s of mtg/aky, one a line, for
its test of whole games:   python3 -I positions.py IN.jsonl OUT.jsonl      then   FILE=OUT.jsonl cargo test ... --test games
"""
import json, sys

def convert(g):
    sides, more = [], []
    for s in g["players"]:
        # Counters go by name: of several of one name only the one that has some.
        marked = {p["name"]: j for j, p in reversed(list(enumerate(s["board"]))) if p.get("counters")}
        board = [p for j, p in enumerate(s["board"]) if marked.get(p["name"], j) == j]
        # A host goes by the Aura's name too: of several Auras of one name only the first that has one.
        worn = {p["name"]: j for j, p in reversed(list(enumerate(board))) if "attach" in p}
        board = [p for j, p in enumerate(board) if worn.get(p["name"], j) == j]
        # Library: here the first is on top, there the last.
        sides.append({"life": s["life"], "hand": s["hand"], "graveyard": s["graveyard"], "library": s["library"][::-1],
                      "battlefield": [{"name": p["name"], "tapped": True} if p.get("tapped") else p["name"] for p in board]})
        once = lambda n: sum(p["name"] == n for p in board) == 1
        more.append({"counters": [[p["name"], kind, n] for p in board for kind, n in p.get("counters", {}).items()],
                     "attached": [[p["name"], g["players"][p["attach"][0]]["board"][p["attach"][1]]["name"]] for p in board if "attach" in p and once(p["name"])]})
    return {"name": f"{g['focus']} {g['id']}", "kind": "", "sides": sides, "more": more, "theirs": g["active"] == 1, "turn": g["turn"], "moves": []}

with open(sys.argv[2], "w") as f:
    for l in open(sys.argv[1]):
        f.write(json.dumps(convert(json.loads(l))) + "\n")
