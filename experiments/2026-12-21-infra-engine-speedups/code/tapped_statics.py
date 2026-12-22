"""Which cards have a static ability that reads whether something is tapped, by static mode.
Usage: tapped_statics.py card-data.json"""
import json, sys, collections
data = json.load(open(sys.argv[1]))
cards = data if isinstance(data, list) else list(data.values()) if not "cards" in data else data["cards"]
if isinstance(cards, dict): cards = list(cards.values())
LEAVES = {"SourceIsTapped", "IsTapped", "Tapped", "Untapped"}
def reads(x):
    if isinstance(x, str): return x in LEAVES
    if isinstance(x, list): return any(map(reads, x))
    if isinstance(x, dict): return any(k in LEAVES or reads(v) for k, v in x.items())
    return False
def statics(x):
    """Every static definition anywhere in a card, granted ones too."""
    if isinstance(x, dict):
        if "mode" in x and "affected" in x and ("modifications" in x or "condition" in x): yield x
        for v in x.values(): yield from statics(v)
    elif isinstance(x, list):
        for v in x: yield from statics(v)
out = collections.defaultdict(set)
n = 0
for c in cards:
    for s in statics(c):
        n += 1
        parts = [k for k in ("affected", "condition", "modifications") if reads(s.get(k))]
        if parts:
            m = s["mode"]
            kind = m if isinstance(m, str) else next(iter(m)) if isinstance(m, dict) and "type" not in m else m.get("type", "?")
            out[(kind, "+".join(parts))].add(c.get("name"))
print(len(cards), "cards,", n, "statics")
for k, v in sorted(out.items(), key=lambda kv: -len(kv[1])): print(k, len(v), sorted(map(str, v))[:6])
