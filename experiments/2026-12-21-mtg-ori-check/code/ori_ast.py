# Recovered verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/ori_ast.py), 2026-12-21; ran for the ORI card check.
import json
R = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
FACES = ["Chandra's Fury", "Dark Dabbling", "Enshrouding Mist", "Nissa's Pilgrimage", "Send to Sleep", "Suppression Bonds",
         "Touch of Moonglove", "Vine Snare", "Goblin Glory Chaser", "Joraga Invocation", "Necromantic Summons", "Prism Ring",
         "Sentinel of the Eternal Watch", "Swift Reckoning", "Alhammarret, High Arbiter", "Gaea's Revenge", "Gilt-Leaf Winnower",
         "Honored Hierarch", "Infinite Obliteration", "Kothophed, Soul Hoarder", "Talent of the Telepath",
         "Chandra, Fire of Kaladesh", "Chandra, Roaring Flame", "Erebos's Titan", "Jace, Telepath Unbound",
         "Gideon, Battle-Forged", "Nissa, Sage Animist"]
d = json.load(open(R + 'phase.nosync/data/card-data.json'))
faces = {}


def walk(v):
    if isinstance(v, dict):
        if 'name' in v and 'oracle_text' in v and isinstance(v['name'], str):
            faces.setdefault(v['name'], v)
        for x in v.values():
            walk(x)
    elif isinstance(v, list):
        for x in v:
            walk(x)


walk(d)


def clean(v):
    if isinstance(v, dict):
        return {k: clean(x) for k, x in v.items() if x not in (None, False, [], {}, "") and k not in ('description', 'target_prompt')}
    if isinstance(v, list):
        return [clean(x) for x in v]
    return v


for n in FACES:
    f = faces.get(n)
    print("=====", n)
    if not f:
        print("  NOT FOUND"); continue
    print("  ORACLE:", f['oracle_text'].replace("\n", " | "))
    for k in ('keywords', 'abilities', 'triggers', 'static_abilities', 'replacements', 'casting_options', 'additional_cost'):
        for i, a in enumerate(f.get(k) or []):
            desc = a.get('description') if isinstance(a, dict) else None
            print(f"  {k}[{i}]", ("<" + desc[:80] + ">") if desc else "", json.dumps(clean(a), separators=(',', ':'))[:900])
