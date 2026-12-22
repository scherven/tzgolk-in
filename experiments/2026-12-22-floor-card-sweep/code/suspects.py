"""Suspect strikes from a card sweep: suspects.py SWEEP.jsonl CARD-DATA.json [KIND [N]]

Per card and play (cast, or ability): how often the floor left it open, struck
it as doing nothing or harmful (forced passes in idle steps left out). A play
struck in every position it was offered in is a suspect. Prints suspects by
kind of strike, with the engine state paths that changed though the floor saw
nothing (paths common to most strikes are the cost and are left out).
KIND: nothing | harmful | accept | decline | cost | wins | upkeep | paths
"""
import json, re, sys, random
from collections import Counter, defaultdict

cd = json.load(open(sys.argv[2]))
kind = sys.argv[3] if len(sys.argv) > 3 else None
N = int(sys.argv[4]) if len(sys.argv) > 4 else 40


def face(n):
    return cd.get(n.split(' // ')[0].lower()) or cd.get(n.lower()) or {}


def text(n):
    return re.sub(r'\([^)]*\)', '', face(n).get('oracle_text') or '').replace('\n', ' / ')[:330]


plays, other, places = defaultdict(Counter), defaultdict(Counter), defaultdict(Counter)
paths, nums, pc = {}, {}, Counter()
cards = unsup = errs = np = 0
CHOICES = ('OptionalEffectChoice', 'OptionalCostChoice', 'ModeChoice', 'AbilityModeChoice', 'ChooseXValue')
for l in open(sys.argv[1]):
    try:
        r = json.loads(l)
    except ValueError:
        continue  # a line still being written
    cards += 1
    if not r.get('supported', True):
        unsup += 1
        continue
    if r.get('errors') or r.get('panic'):
        errs += 1
    for row in r.get('rows', []):
        for o in row['opts']:
            what, mark = o[0], o[1]
            if row['wait'] == 'Priority':
                if what.startswith('PassPriority'):
                    continue
                k = (r['card'], re.sub(r'(Object|cards?)=\d+', r'\1', what)[:90])
                if 'idle_step' in mark:
                    places[k]['idle'] += 1
                    continue
                places[k]['real'] += 1
                plays[k][mark or 'open'] += 1
                if len(o) > 2:
                    nums.setdefault(k, o[2])
                if len(o) > 3:
                    np += 1
                    p = set(re.sub(r'\d+', '#', x) for x in o[3])
                    pc.update(p)
                    paths.setdefault(k, set()).update(p)
            elif row['wait'] in CHOICES:
                k = (r['card'], row['wait'], what[:90])
                other[k][mark or 'open'] += 1
                if len(o) > 2:
                    nums.setdefault(k, o[2])
common = {p for p, c in pc.items() if c > 0.25 * np}
print(f'{cards} cards, {unsup} not fully supported (left out), {errs} with setup errors; {len(plays)} plays')


def struck(c, w):
    return c.get('struck ' + w, 0) + c.get('against ' + w, 0)


def always(c, w):
    return struck(c, w) and struck(c, w) + struck(c, 'land') + struck(c, 'land_first') == sum(c.values())


sus = {'nothing': [k for k, c in plays.items() if always(c, 'does_nothing')],
       'harmful': [k for k, c in plays.items() if always(c, 'harmful') or ('open' not in c and struck(c, 'does_nothing') and struck(c, 'harmful'))]}
for a, name in (('true', 'accept'), ('false', 'decline')):
    sus[name] = [k for k, c in other.items() if k[1].startswith('Optional') and '=' + a in k[2] and 'open' not in c and any(x.startswith(('struck', 'against')) for x in c)]
sus['cost'] = [k for k, c in other.items() if not k[1].startswith('Optional') and 'open' not in c and any(x.startswith(('struck', 'against')) for x in c)]
sus['wins'] = [k for k, c in plays.items() if c.get('forced wins_now')]
sus['upkeep'] = [k for k, c in places.items() if c['idle'] and not c['real']]
print({k: len(v) for k, v in sus.items()})
if kind == 'paths':
    c = Counter()
    for k in sus['nothing']:
        c.update(paths.get(k, set()) - common)
    for p, n in c.most_common(N):
        print(n, p)
elif kind:
    L = sorted(sus[kind])
    random.Random(5).shuffle(L)
    for k in L[:N]:
        extra = sorted(paths.get(k, set()) - common)[:5] if kind == 'nothing' else ''
        print('-', *k, dict(plays.get(k) or other.get(k) or places[k]), nums.get(k, ''), extra, '\n      ', text(k[0]))
