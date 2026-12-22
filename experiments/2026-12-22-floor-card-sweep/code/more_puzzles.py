"""Adds the sweep's faults to mtg/puzzles/floor.json as F15 onwards (run from
the repo root). F01 to F14 come from make_puzzles.py of
2026-12-22-mtg-floor-review-probes: after running that, run this again."""
import json
from pathlib import Path

L = lambda n, k: [n] * k
BEARS = {"battlefield": ["Forest", "Runeclaw Bear", "Centaur Courser"]}
NEW = [
    ("cancel-no-target", "Fleeting Flight begun with only their creatures to put it on: backing out is open", "keep:Fleeting Flight",
     {"hand": ["Fleeting Flight"], "battlefield": L("Plains", 2)}, BEARS),
    ("ritual", "mana in the pool is something", "open:Dark Ritual|PassPriority",
     {"hand": ["Dark Ritual", "Crypt Feaster"], "battlefield": L("Swamp", 2)}, BEARS),
    ("class-level", "a Class level is something", "open:Ranger Class|PassPriority",
     {"battlefield": L("Forest", 3) + ["Ranger Class"]}, BEARS),
    ("spell-land", "a spell with a land on its back is not a land drop missed", "open:Boggart Trawler|PassPriority",
     {"hand": ["Boggart Trawler"], "battlefield": L("Swamp", 6)}, BEARS),
    ("armageddon", "a symmetrical trade is the seat's to judge", "open:Armageddon|PassPriority",
     {"hand": ["Armageddon"], "battlefield": L("Plains", 4) + ["Serra Angel"]}, BEARS),
    ("tutor-to-top", "two life for the best card on top is a trade", "open:Cruel Tutor|PassPriority",
     {"hand": ["Cruel Tutor"], "battlefield": L("Swamp", 3)}, BEARS),
    ("infect", "poison is not damage to life: no lethal attack", "open-at:DeclareAttackers",
     {"battlefield": ["Forest", "Glistener Elf"]}, {"life": 1, "battlefield": ["Forest"]}),
    ("next-spell", "a promise about the next spell is something", "open:Mistrise Village|PassPriority",
     {"hand": ["Runeclaw Bear"], "battlefield": ["Mistrise Village", "Island"] + L("Forest", 2)}, BEARS),
    ("skip-combat", "making them skip combat is something", "open:Empty City Ruse|PassPriority",
     {"hand": ["Empty City Ruse"], "battlefield": L("Plains", 4)}, BEARS),
    ("untap-land", "untapping a land is something", "open:Voyaging Satyr|PassPriority",
     {"battlefield": ["Voyaging Satyr", {"name": "Forest", "tapped": True}, "Forest"]}, BEARS),
]
f = Path("mtg/puzzles/floor.json")
old = [p for p in json.loads(f.read_text()) if int(p["name"][1:3]) <= 14]
new = [dict(name=f"F{i}-{n}", about=a, turn=5, me=me, opp=opp, goals=[g], until=0) for i, (n, a, g, me, opp) in enumerate(NEW, 15)]
# F25 to F31 ("loses now") are written by hand in the file itself.
last = [p for p in json.loads(f.read_text()) if int(p["name"][1:3]) >= 25]
f.write_text("[\n" + ",\n".join(json.dumps(p) for p in old + new + last) + "\n]\n")
print(len(old), "+", len(new))
