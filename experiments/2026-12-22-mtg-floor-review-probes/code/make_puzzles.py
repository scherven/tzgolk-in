"""Write mtg/puzzles/floor.json (the probes as regression puzzles) and
controls.json (moves the floor must still strike; read with read.py).
Run from the repo root after probes.py has written probes.json."""
import json
from pathlib import Path

HERE = Path(__file__).parent
probes = {p["name"]: p for p in json.loads((HERE / "probes.json").read_text())}
life = {p["name"]: p for p in json.loads((HERE / "lifelink.json").read_text())}

GOALS = [
    ("hart", "open:Burnished Hart|PassPriority", "a 2/2 for two lands: left open"),
    ("skeleton", "open:Reassembling Skeleton|PassPriority", "an ability that brings its own card back does something"),
    ("gainland", "open:Bloodfell Caves|Swamp", "both lands leave the two-drop castable: which one is open"),
    ("rallier", "open:Squad Rallier|PassPriority", "looking at four cards does something, whatever is there"),
    ("vivien", "open:Vivien Reid|PassPriority", "a +1 that may find nothing is still worth it"),
    ("gourmand", "open:accept=true|accept=false", "a 1/1 for a card: left open"),
    ("ballista", "open:Chronomaton|PassPriority", "a counter on the ability's own source does something"),
    ("fog", "open:Fog|PassPriority", "Fog with attackers coming does something"),
    ("nightswhisper", "open:Night's Whisper|PassPriority", "two cards for two life: left open"),
    ("grow", "open:Grow from the Ashes|PassPriority", "fetching a land does something"),
]
out = []
for i, (k, goal, about) in enumerate(GOALS, 1):
    out.append({**probes[k], "name": f"F{i:02d}-{k}", "about": about, "goals": [goal]})
out.append({**life["lifelink-heuristic"], "name": "F11-not-lethal-lifelink",
            "about": "two 3/3s, opponent at 3 with a lifelink 1/1: not lethal, and all-in loses to the swing back"})
out.append({**life["control-heuristic"], "name": "F12-lethal-without-lifelink",
            "about": "the same with no lifelink: lethal, attack"})
wurm = {"battlefield": ["Forest", {"name": "Craw Wurm", "tapped": True}]}
out.append(dict(name="F13-pacified-cant-swing-back", about="Pacifism on their only creature: attacking is safe, so it is open", turn=5,
                me={"life": 4, "hand": ["Pacifism"], "battlefield": ["Plains", "Plains", "Centaur Courser"]}, opp=wurm,
                goals=["cast:Pacifism", "open-at:DeclareAttackers"], until=0))
out.append(dict(name="F14-land-on-top", about="Campus Guide may put a land on top: with lands enough you may not want it, so it is open", turn=5,
                me={"hand": ["Campus Guide"], "battlefield": ["Forest"] * 5}, opp={"battlefield": ["Forest"]},
                goals=["cast:Campus Guide", "open:accept=true|accept=false"], until=0))
Path("mtg/puzzles/floor.json").write_text("[\n" + ",\n".join(json.dumps(p) for p in out) + "\n]\n")

FOREST = {"battlefield": ["Forest"]}
CONTROLS = [
    ("ghoul-big", "Hungry Ghoul eats a 3/3 for a counter", {"battlefield": ["Swamp"] * 3 + ["Hungry Ghoul", "Centaur Courser"]}),
    ("fog-own-turn", "Fog on my own turn with no attack", {"hand": ["Fog"], "battlefield": ["Forest"] * 2}),
    ("stab-own", "removal with only my own creature to hit", {"hand": ["Stab"], "battlefield": ["Swamp"] * 2 + ["Healer's Hawk"]}),
    ("signinblood", "Sign in Blood: which player", {"hand": ["Sign in Blood"], "battlefield": ["Swamp"] * 3}),
    ("tapland-costs-a-spell", "two Swamps and a three-drop: the gain-land must stay struck",
     {"hand": ["Bloodfell Caves", "Swamp", "Crypt Feaster"], "battlefield": ["Swamp"] * 3}),
    ("unsummon-own", "bounce with only my own 3/3", {"hand": ["Unsummon"], "battlefield": ["Island"] * 2 + ["Centaur Courser"]}),
]
(HERE / "controls.json").write_text(json.dumps(
    [dict(name=n, about=a, turn=5, me=me, opp=FOREST, goals=["survive"], until=0) for n, a, me in CONTROLS], indent=1))
print(len(out), "puzzles,", len(CONTROLS), "controls")
