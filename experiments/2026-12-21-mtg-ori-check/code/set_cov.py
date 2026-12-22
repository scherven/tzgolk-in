# Recovered verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/set_cov.py), 2026-12-21; ran for the ORI card check.
import json, sys
R = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
code = sys.argv[1]
p = json.load(open(R + 'data.nosync/draft-pools.json'))[code]
cards = {}
for sh in [s for s in p['sheets'] if s not in ('basic', 'land', 'foil', 'foilLand')]:
    for c in p['sheets'][sh]['cards']:
        cards[c['name']] = c['rarity']
d = json.load(open(R + 'phase.nosync/data/coverage-data.json'))
by = {e['card_name']: e for e in d['cards']}
bad = []
for name, r in sorted(cards.items(), key=lambda t: (t[1], t[0])):
    for face in name.split(' // '):
        e = by.get(face)
        if e is None:
            bad.append((r, face, [('NOT IN COVERAGE', '')]))
        elif not e['supported']:
            bad.append((r, face, [(g['handler'], g['source_text']) for g in e.get('gap_details', [])]))
print(len(cards), code, 'cards;', len(bad), 'faces with gaps; sheets:', list(p['sheets']))
for r, n, g in bad:
    print(f"[{r}] {n}")
    for h, s in g:
        print(f"    {h} :: {s[:170]}")
