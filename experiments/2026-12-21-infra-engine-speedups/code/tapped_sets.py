"""Of the cards with a continuous static that reads tapped status, which are in FDN, DSK or KTK? And which cards untap as a cost?
usage: tapped_sets.py card-data.json draft-pools.json"""
import json, sys
exec(open(__file__.replace("tapped_sets.py", "tapped_statics.py")).read().split("out = collections")[0])
name_of = lambda c: str(c.get("name"))
cont = {name_of(c) for c in cards for s in statics(c)
        if (s["mode"] if isinstance(s["mode"], str) else next(iter(s["mode"]))) == "Continuous" and any(reads(s.get(k)) for k in ("affected", "condition", "modifications"))}
def in_cost(x):
    """Does a cost untap something: {Q}, or "untap a tapped creature you control"?"""
    if isinstance(x, dict):
        return x.get("type") == "Untap" or (x.get("direction") or {}) == {"type": "Untap"} or any(in_cost(v) for v in x.values())
    return isinstance(x, list) and any(in_cost(v) for v in x)
def untap_cost(x):
    if isinstance(x, dict):
        return any((k == "cost" or k.endswith("_cost")) and in_cost(v) or untap_cost(v) for k, v in x.items())
    return isinstance(x, list) and any(untap_cost(v) for v in x)
unt = {name_of(c) for c in cards if untap_cost(c)}
raw = open(sys.argv[2]).read()
pools = json.loads(raw)
print("card data:", len(cards), "cards;", len(cont), "with a continuous static that reads tapped status;", len(unt), "with an untap cost:", sorted(unt))
for s in ("FDN", "DSK", "KTK"):
    p = pools.get(s) or pools.get(s.lower()) if isinstance(pools, dict) else next((q for q in pools if q.get("code", "").upper() == s), None)
    if p is None:
        print(s, "not found"); continue
    t = json.dumps(p).lower()
    print(s, "tapped:", sorted(n for n in cont if json.dumps(n.lower()) in t), " untap costs:", sorted(n for n in unt if json.dumps(n.lower()) in t))
