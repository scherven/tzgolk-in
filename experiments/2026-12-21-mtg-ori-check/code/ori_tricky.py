# Recovered verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/ori_tricky.py), 2026-12-21; ran for the ORI card check.
import json
R = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
p = json.load(open(R + 'data.nosync/draft-pools.json'))['ori']
names = set()
for sh in ('common', 'uncommon', 'rareMythic'):
    for c in p['sheets'][sh]['cards']:
        names.update(c['name'].split(' // '))
d = json.load(open(R + 'phase.nosync/data/coverage-data.json'))


def tree(n, ind=0):
    out = []
    for x in n:
        det = ", ".join(f"{a}={b}" for a, b in x.get('details', []))
        out.append("  " * ind + f"{x.get('label')} [{det}]")
        out += tree(x.get('children', []), ind + 1)
    return out


for e in d['cards']:
    if e['card_name'] in names and e['supported'] and any(k in e.get('oracle_text', '') for k in ('Spell mastery', 'transformed', 'renowned')):
        print("==", e['card_name'], "::", e.get('oracle_text', '').replace("\n", " | "))
        print("\n".join(tree(e['parse_details'], 1)))
