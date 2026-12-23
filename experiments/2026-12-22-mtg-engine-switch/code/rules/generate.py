"""Random positions for the two engines.   python3 -I generate.py OUT.jsonl N SEED [--cards FILE] [--skip FILE] [--focus NAME]

--cards: one card a line ("hand NAME" lines of an older list are read too). --skip: cards to leave out (known faults), one a line."""
import argparse, json, os, random, re
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, '../../../..'))
CARDS = os.path.join(REPO, 'experiments/2026-12-22-infra-antikythera-test/code/cards.txt')
DATA = os.path.join(REPO, 'mtg/phase.nosync/client/public/card-data.json')
BASICS = ['Plains', 'Island', 'Swamp', 'Mountain', 'Forest']
PERMANENT = {'Creature', 'Artifact', 'Enchantment', 'Planeswalker', 'Land'}

def names(f):
    out = []
    for l in open(f):
        l = l.strip()
        if not l or l.startswith('#'): continue
        if l.split(' ')[0] in ('board', 'attack'): continue
        out.append(l[5:] if l.startswith('hand ') else l)
    return list(dict.fromkeys(out))

class Card:
    def __init__(s, n, d):
        c = d.get(n.lower()) or d.get(n.split(' // ')[0].lower())
        s.name, t = n, c['card_type']
        s.types, s.sub = set(t['core_types']), set(t['subtypes'])
        s.legendary = 'Legendary' in t['supertypes']
        s.text = c['oracle_text'] or ''
        q = c['toughness']
        s.empty = 'Creature' in s.types and q is not None and q.get('value') == 0 and q['type'] == 'Fixed'
        s.star = q is not None and q['type'] != 'Fixed'
        s.permanent = bool(s.types & PERMANENT)
        s.mana = 'Land' not in s.types and bool(re.search(r'\{T\}[^\n"]*:[^\n"]*\b[Aa]dd ', s.text))
        s.aura, s.equipment = 'Aura' in s.sub, 'Equipment' in s.sub
        s.instant = 'Instant' in s.types or bool(re.search(r'(^|\n)Flash\b', s.text))
        s.loyal = 'Planeswalker' in s.types
        s.setup = not s.sub & {'Room', 'Saga'} and not re.search(r'(^|\n)Enchant (player|land)|You control enchanted|can.t enter the battlefield', s.text)
        s.mine = bool(re.search(r'(^|\n)Enchant [^\n]*you control', s.text))

def position(r, i, cards, by, basics_only=False, focus=None, long=False):
    pool = [c for c in cards if c.name not in BASICS]
    spells = [c for c in pool if 'Land' not in c.types]
    lands = [c for c in pool if 'Land' in c.types]
    board = [c for c in spells if c.permanent and not c.star or c.star]
    # Set up as they never are in a game: a Room with both doors locked, a Saga without lore counters, an Aura for a player, a creature that an Aura has just taken; or as the setup can't: an Aura on a land, what keeps phase from putting the rest there. They are cast instead.
    board = [c for c in board if c.permanent and c.setup]
    active = r.randrange(2)
    creatures = [c for c in board if 'Creature' in c.types]
    sides = []
    for k in range(2):
        b = []
        def put(c):
            if c.legendary and any(x['name'] == c.name for x in b): return None
            p = {'name': c.name}
            if r.random() < .15 and 'Land' not in c.types: p['tapped'] = True
            if 'Creature' in c.types and (c.empty or r.random() < .12): p['counters'] = {'+1/+1': r.randint(1, 3)}
            if 'Creature' in c.types and r.random() < .03: p.setdefault('counters', {})['stun'] = 1
            if c.loyal and r.random() < .7: p['counters'] = {'loyalty': r.randint(1, 9)}
            b.append(p)
            return p
        for _ in range(r.randint(0, 6)): put(r.choice(creatures if r.random() < .6 else board))
        n = r.choice([1, 2, 2, 3, 3, 3])
        few = r.random() < .15
        for x in BASICS:
            for j in range(r.randint(0, 1) if few else n):
                b.append({'name': x, **({'tapped': True} if r.random() < (.5 if few else .12) else {})})
        for _ in range(r.choice([0, 0, 0, 1, 2])):
            if lands: put(r.choice(lands))
        hand = [r.choice(pool if r.random() < .7 else [c for c in pool if c.instant]).name for _ in range(r.randint(0, 4))]
        if r.random() < .25: hand.append(r.choice(BASICS))
        grave = [r.choice(pool).name for _ in range(r.choice([0, 0, 1, 2, 3, 4, 8]))]
        few_names = r.random() < .5
        some = [r.choice(pool).name for _ in range(4)] + BASICS
        library = [r.choice(some if few_names else [r.choice(pool).name, r.choice(BASICS)]) for _ in range(r.choice([12, 12, 12, 2, 7]))]
        sides.append({'life': r.choice([1, 2, 3, 4, 5, 7, 10, 10, 12, 15, 20, 20, 21, 25]), 'hand': hand, 'graveyard': grave, 'library': library, 'board': b})
    # Every card gets its turn as the one looked at.
    c = by[focus] if focus else spells[i % len(spells)]
    who = active if r.random() < .75 or not c.instant and not c.permanent else 1 - active
    if c.permanent and c.setup and r.random() < .5:
        p = {'name': c.name}
        if c.empty: p['counters'] = {'+1/+1': 2}
        if c.loyal: p['counters'] = {'loyalty': r.randint(2, 9)}
        b = sides[who]['board']
        if c.legendary: b[:] = [x for x in b if x['name'] != c.name]
        b.insert(0, p)
    elif 'Flashback' in c.text and r.random() < .4 or 'from your graveyard' in c.text and c.permanent and r.random() < .3:
        sides[who]['graveyard'].append(c.name)
    else:
        sides[who]['hand'].insert(0, c.name)
    # Auras need something to enchant; Equipment is attached half of the time. By name in Antikythera, so the host's name must be the only one.
    for k in range(2):
        keep = []
        for p in sides[k]['board']:
            x = by.get(p['name'])
            if x and (x.aura or x.equipment and r.random() < .5):
                hosts = [(s, j) for s in range(2) for j, h in enumerate(sides[s]['board']) if h is not p and by.get(h['name']) and 'Creature' in by[h['name']].types
                         and sum(g['name'] == h['name'] for z in sides for g in z['board']) == 1 and (x.aura and not x.mine or s == k) and h['name'] not in ('Progenitus',)]
                if hosts: p['host'] = r.choice(hosts)[0:2]; p['hostname'] = sides[p['host'][0]]['board'][p['host'][1]]['name']
                elif x.aura: continue
            keep.append(p)
        sides[k]['board'] = keep
    # What makes its host something else than a creature (Imprisoned in the Moon) is there alone.
    alone = {p['hostname'] for s in sides for p in s['board'] if 'host' in p and 'loses all other card types' in by[p['name']].text}
    for s in sides:
        s['board'] = [p for p in s['board'] if p.get('hostname') not in alone or 'loses all other card types' in by[p['name']].text or not by[p['name']].aura]
        for p in s['board']:
            if p.get('hostname') in alone and by[p['name']].equipment: p.pop('host'); p.pop('hostname')
    # A creature as large as a graveyard needs one.
    if any(by[p['name']].star for s in sides for p in s['board'] if p['name'] in by):
        for s in sides:
            while len(s['graveyard']) < 2: s['graveyard'].append(r.choice(creatures).name)
    # In some positions a shuffle changes nothing: every library card is the same.
    if r.random() < .35:
        for s in sides: s['library'] = [r.choice(s['library'])] * len(s['library'])
        # A library of Progenitus only: phase mills it with Sphinx's Tutelage for ever.
        for s in sides: s['library'] = ['Forest' if n == 'Progenitus' else n for n in s['library']]
    for k in range(2):
        for p in sides[k]['board']:
            if 'host' in p:
                s = p.pop('host')[0]; n = p.pop('hostname')
                p['attach'] = [s, next(j for j, h in enumerate(sides[s]['board']) if h['name'] == n)]
    x = r.random()
    who = r.randrange(2)
    combat = {'kind': 'combat', 'trick': r.choice([None, ['attackers', who], ['blockers', who], ['blockers', who], ['begin', who], ['endcombat', who]])}
    turn = {'kind': 'pass', 'trick': r.choice([None, ['end', 1 - active], ['main1', 1 - active], ['upkeep', who], ['draw', who], ['end', active]])}
    play = {'kind': 'play'}
    stages = ([play] if x < .2 else [play, play] if x < .32 else [play, combat] if x < .47 else [combat] if x < .6 else [combat, play] if x < .67 else [{'kind': 'respond'}] if x < .77
              else [turn] if x < .85 else [play, turn] if x < .92 else [turn, combat] if x < .96 else [combat, turn])
    if long:
        # As many more stages as `long` says (from, to), one after another: what an earlier play leaves behind (until end of turn, this turn, counted) meets later ones.
        fight = lambda: {'kind': 'combat', 'trick': r.choice([None, ['attackers', r.randrange(2)], ['blockers', r.randrange(2)], ['begin', r.randrange(2)]])}
        one = lambda: r.choice([play, play, play, {'kind': 'respond'}, fight(), {'kind': 'pass', 'trick': r.choice([None, ['end', 1 - active], ['upkeep', r.randrange(2)], ['main1', r.randrange(2)]])}])
        stages = [dict(play)] + [dict(one()) for _ in range(r.randint(*long))]
    mana = sorted({p['name'] for s in sides for p in s['board'] if p['name'] in by and by[p['name']].mana} | {n for s in sides for z in ('hand', 'library', 'graveyard') for n in s[z] if n in by and by[n].mana})
    return {'id': i, 'seed': r.getrandbits(40), 'focus': c.name, 'active': active, 'turn': 6 + active, 'players': sides, 'stages': stages, 'mana': mana, 'keep': 2}

def pool(cards_file=CARDS, skip=None):
    d = json.load(open(DATA))
    no = set(names(skip)) if skip else set()
    cards = [Card(n, d) for n in names(cards_file) if n not in no]
    return cards, {c.name: c for c in cards}

if __name__ == '__main__':
    a = argparse.ArgumentParser(); a.add_argument('out'); a.add_argument('n', type=int); a.add_argument('seed', type=int)
    a.add_argument('--cards', default=CARDS); a.add_argument('--skip'); a.add_argument('--focus'); a.add_argument('--long', nargs='?', const='2,4', type=lambda t: tuple(map(int, t.split(','))))
    a = a.parse_args()
    cards, by = pool(a.cards, a.skip)
    with open(a.out, 'w') as f:
        for i in range(a.n):
            f.write(json.dumps(position(random.Random(f'{a.seed} {i}'), i, cards, by, focus=a.focus, long=a.long)) + '\n')
