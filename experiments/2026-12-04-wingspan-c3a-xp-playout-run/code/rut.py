# recovered verbatim from wingspan/data.nosync/experiments/c3a-rut/rut.py (style-profile script used for c3a-same-rut and c3a-rut-origin); never committed; copied by the 2026-12-21 Wingspan backfill
"""Play-style profiles: c2d gen29 vs c3a gen11 vs their net (same seeds).
usage: rut.py NAME=games.jsonl:shadow.jsonl ...  -> profile per (run, side) and distances."""
import json, sys, re, collections as C, math

def load(gj, sj):
    games = [json.loads(l) for l in open(gj)]
    sh = [json.loads(l) for l in open(sj)]
    return games, sh

def step(x): return x['step'] if x['side'] == 'ours' else x['theirs']

def cat(s): return {"Action(1)": "food", "Action(2)": "eggs", "Action(3)": "cards"}.get(s, "bird")

def profile(games, sh, side):
    n = len(games)
    p = {}
    seat_key = 'us' if side == 'ours' else 'them'
    bd = C.Counter(); birds = C.Counter(); hab = C.Counter(); nb = 0; eggs = 0; tucked = 0
    for g in games:
        o = g['our_seat']; i = o if side == 'ours' else 1 - o
        for k, v in re.findall(r'(\w+): (-?\d+)', g['breakdown'][i]): bd[k] += int(v)
        bs = g['boards'][i]['birds']; nb += len(bs)
        for b in bs:
            birds[b['bird']] += 1; hab[b['hab']] += 1; eggs += b['eggs']
    for k in ('birds', 'bonus', 'goals', 'eggs', 'cached', 'tucked'): p[f'pts_{k}'] = bd[k] / n
    p['pts_total'] = sum(bd[k] for k in ('birds', 'bonus', 'goals', 'eggs', 'cached', 'tucked')) / n
    p['birds_on_board'] = nb / n
    for h in ('Forest', 'Grassland', 'Wetland'): p[f'hab_{h}'] = hab[h] / n
    xs = [x for x in sh if x['side'] == side]
    ca = [x for x in xs if x['frame'] == 'ChooseAction']
    for rd in range(4):
        ys = [x for x in ca if x['round'] == rd]; c = C.Counter(cat(step(x)) for x in ys)
        for k in ('bird', 'food', 'eggs', 'cards'): p[f'r{rd+1}_{k}'] = c[k] / max(1, len(ys))
    p['turns_choose'] = len(ca) / n
    for f, lab in (("FoodBonus", "up_forest"), ("EggBonus", "up_grass"), ("CardBonus", "up_wet")):
        ys = [x for x in xs if x['frame'] == f]
        p[lab] = sum(step(x) != 'Stop' for x in ys) / max(1, len(ys))
    ys = [x for x in xs if x['frame'] == 'OfferBrown']
    p['brown_yes'] = sum(step(x) not in ('Stop', 'No') for x in ys) / max(1, len(ys))
    p['brown_used_pg'] = sum(step(x) not in ('Stop', 'No') for x in ys) / n
    # setup: birds kept = 5 - discards; bonus kept
    sd = [x for x in xs if x['frame'] == 'SetupDiscardBird' and step(x) != 'Stop']
    p['setup_birds_kept'] = 5 - len(sd) / n
    return p, birds, n

def cos(a, b):
    k = set(a) | set(b)
    num = sum(a[x] * b[x] for x in k); den = math.sqrt(sum(v * v for v in a.values()) * sum(v * v for v in b.values()))
    return num / den

runs = {}
for arg in sys.argv[1:]:
    name, rest = arg.split('=', 1); gj, sj = rest.split(':')
    games, sh = load(gj, sj)
    for side, lab in (('ours', name), ('theirs', f'them({name})')):
        runs[lab] = profile(games, sh, side)

labs = list(runs)
keys = list(runs[labs[0]][0])
print(f"{'':18s}" + ''.join(f"{l:>16s}" for l in labs))
for k in keys:
    print(f"{k:18s}" + ''.join(f"{runs[l][0][k]:16.3f}" for l in labs))
print("\nbird-choice similarity (cosine of birds-on-board frequency):")
for i, a in enumerate(labs):
    print(f"{a:18s}" + ''.join(f"{cos(runs[a][1], runs[b][1]):16.3f}" for b in labs))
# style distance on rate features (action mix + upgrades + habitats), normalised
feat = [k for k in keys if k.startswith(('r1', 'r2', 'r3', 'r4', 'up_', 'brown_yes'))]
print("\nstyle distance (L1 over action-mix/upgrade rates):")
for a in labs:
    print(f"{a:18s}" + ''.join(f"{sum(abs(runs[a][0][k]-runs[b][0][k]) for k in feat):16.2f}" for b in labs))
print("\nbirds: top 12 per player (per game)")
for l in labs:
    b, n = runs[l][1], runs[l][2]
    print(f"  {l}: " + ', '.join(f"{x} {c/n:.2f}" for x, c in b.most_common(12)))
