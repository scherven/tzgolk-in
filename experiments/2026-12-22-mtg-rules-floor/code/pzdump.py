"""Print one puzzle game's decisions: python pzdump.py FILE.jsonl NAME_PREFIX [game]"""
import json, sys
f, pre = sys.argv[1], sys.argv[2]
k = int(sys.argv[3]) if len(sys.argv) > 3 else 0
for line in open(f, encoding="utf-8"):
    ev = json.loads(line)
    if pre not in ev["agents"][0]:
        continue
    g = ev["matches"][0]["games"][k]
    print(ev["agents"][0], g["end"], "winner", g["winner"])
    last = g.get("last") or {}
    print("END life", [p["life"] for p in last.get("players", [])], "bf", [(o["name"], o["controller"], o.get("pt"), o["tapped"]) for o in last.get("battlefield", [])],
          "hand0", last.get("players", [{}])[0].get("hand"))
    for d in g["decisions"]:
        t = d.get("t") or {}
        o = t.get("options", [])
        c = d["c"]
        ch = o[c] if isinstance(c, int) and c < len(o) else json.dumps(c)[:160]
        if d["n"] < 2 and not isinstance(c, dict) and "Pass" in ch:
            continue
        print(d["p"], t.get("turn"), t.get("phase"), t.get("waiting", "")[:30], "|", ch[:120], "| n", d["n"], d.get("a") or "", "|", [x[:60] for x in o][:6])
    break
