#!/usr/bin/env python3.12
"""Counts the rules building blocks of a set's cards from phase's parsed card data (read-only).
Usage: python3.12 count_blocks.py [--list]     (writes blocks.json next to itself)
A block is (family, name): effect, modification (continuous change), trigger, static, keyword, cost, target (what a
target/subject refers to), filter (property or card type tested), quantity (computed number), condition, replacement, misc
(modal, "may", several targets, durations, player scope ...). Anything unknown lands in 'other', so nothing is dropped.
Base rules (turns, stack, priority, combat, layers, mana payment, state-based actions, legends) are not counted."""
import json, sys, os
from collections import Counter, defaultdict
from itertools import combinations
R = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/'
HERE = os.path.dirname(os.path.abspath(__file__))
DB = json.load(open(R + 'phase.nosync/client/public/card-data.json'))
POOLS = json.load(open(R + 'data.nosync/draft-pools.json'))
SKIP = {'metadata','legalities','printings','rulings','oracle_text','description','rarities','color_identity','scryfall_oracle_id','name',
        'flavor_name','face_name','mode_descriptions','brawl_commander','is_commander','is_oathbreaker','bracket_signals','non_ability_text',
        'mana_cost','card_type','power','toughness','loyalty','color_override','layout','face_index','target_prompt','parse_warnings','fragment'}
COND = {'condition','constraint','conditions','activation_restrictions','inner','casting_restrictions'}
NUM = {'count','amount','value','lhs','rhs','max','min','dynamic_count','qty','power','toughness','offset'}
TRIVIAL = {'Fixed','Ref','Cost','NoCost','Composite','Single','Typed','Mandatory'}

def head(x):
    if isinstance(x, str): return x
    if isinstance(x, dict): return x.get('type') or next(iter(x), '?')
    return str(x)

def blocks(card):
    out = Counter()
    add = lambda fam, n: out.update([(fam, n)])
    def walk(o, key, parent=None):
        if isinstance(o, list):
            for x in o: walk(x, key, parent)
            return
        if key == 'keywords' or key == 'extra_keywords' or key == 'keyword':
            if o is not None and not isinstance(o, bool): add('keyword', head(o))
            if isinstance(o, dict):
                for k, v in o.items(): walk(v, 'kwarg')
            return
        if key == 'type_filters':
            if isinstance(o, dict):
                add('filter', 'type:' + head(o)); return
            if o not in ('Card', 'Any', 'Permanent'): add('filter', 'type:' + str(o))
            return
        if not isinstance(o, dict):
            if key == 'duration' and isinstance(o, str): add('misc', 'duration:' + o)
            if key == 'optional' and o is True: add('misc', 'you may')
            if key == 'without_paying_mana_cost' and o: add('misc', 'free cast')
            return
        t = o.get('type')
        t = t if isinstance(t, str) else None
        if key == 'effect':
            if not t:
                for k, v in o.items(): walk(v, k, o)
                return
            n = t
            if n == 'ChangeZone': n += f":{o.get('origin') or 'any'}>{o.get('destination')}"
            if n == 'Token':
                ty = [x for x in o.get('types', []) if x in ('Treasure','Food','Clue','Map','Blood','Shard','Glimmer','Role','Equipment','Aura','Enchantment')]
                if ty: add('misc', 'token:' + '/'.join(ty))
            if n == 'Choose': n += ':' + head(o.get('choice_type'))
            add('effect', n)
        elif key == 'triggers' or key == 'trigger':
            m = head(o.get('mode')) if o.get('mode') else 'none'
            if m == 'ChangesZone':
                a, b = o.get('origin'), o.get('destination')
                m = 'enters' if b == 'Battlefield' else 'dies' if (a, b) == ('Battlefield', 'Graveyard') else f'moves {a}>{b}'
            if m == 'Phase': m = 'phase:' + str(o.get('phase'))
            if o.get('mode'): add('trigger', m)
            if set(o.get('trigger_zones') or ['Battlefield']) != {'Battlefield'}: add('misc', 'works outside battlefield')
        elif key == 'static_abilities':
            add('static', head(o.get('mode')))
            if set(o.get('active_zones') or ['Battlefield']) != {'Battlefield'}: add('misc', 'works outside battlefield')
        elif key in ('replacements', 'replacement'):
            add('replacement', f"{head(o.get('event'))}:{o.get('destination_zone') or ''}")
        elif key == 'modifications' or key == 'additional_modifications': add('modification', head(o))
        elif key in ('cost', 'costs'):
            if t and t not in TRIVIAL: add('cost', t)
            if 'X' in (o.get('shards') or []): add('cost', 'X')
        elif key == 'additional_cost': add('cost', 'additional:' + str(t))
        elif key == 'properties':
            add('filter', str(t) + (':' + str(o.get('zone')) if t == 'InZone' else ''))
        elif key in ('qty',): add('quantity', str(t))
        elif key in COND and t and t not in TRIVIAL: add('condition', t)
        elif key in NUM and t and t not in TRIVIAL: add('quantity', t)
        elif key == 'modal': add('misc', 'modal')
        elif key == 'multi_target': add('misc', 'several / up to N targets')
        elif key == 'player_scope': add('misc', 'each player:' + str(t))
        elif key in ('target','affected','valid_card','valid_target','valid_source','filter','filters','owner','player','card_filter','spell_filter','object_filter','attachment'):
            if t and t not in TRIVIAL: add('target', t)
        elif t and t not in TRIVIAL: add('other', f'{key}:{t}')
        elif key in ('casting_options','deck_copy_limit','solve_condition','strive_cost','cleave_variant','pregame_color_choice'): add('other', key)
        for k, v in o.items():
            if k in SKIP and not (k in ('power','toughness') and isinstance(v, dict)): continue
            if k in ('type','origin','destination','event','destination_zone'): continue
            if v is None or v is False or v == [] or v == {}: continue
            if k == 'mode' and isinstance(v, dict):
                for a, b in v.items(): walk(b, a)      # e.g. ReduceCost{...}
                continue
            if k == 'mode': continue
            walk(v, k, o)
    for k in card:
        if k in SKIP or card[k] in (None, [], {}, False): continue
        walk(card[k], k)
    if 'X' in ((card.get('mana_cost') or {}).get('shards') or []): out[('cost', 'X')] += 1
    if 'Planeswalker' in card['card_type']['core_types']: out[('misc', 'planeswalker')] += 1
    if 'Class' in card['card_type']['subtypes']: out[('misc', 'class')] += 1
    if 'Saga' in card['card_type']['subtypes']: out[('misc', 'saga')] += 1
    if card.get('layout'): out[('misc', 'layout:' + card['layout'])] += 1
    if any('/' in s for s in ((card.get('mana_cost') or {}).get('shards') or [])): out[('cost', 'hybrid')] += 1
    return out

def names(code):
    if code == 'fdn': return sorted(json.load(open(R + 'data.nosync/human/fdn-cards.json')))
    s = set()
    for sh in POOLS[code]['sheets'].values(): s |= {c['name'] for c in sh['cards']}
    return sorted(s)

def faces(name):
    if name.lower() in DB: 
        c = DB[name.lower()]; out = [c]
        if c.get('layout') and '//' not in name:   # find the other face through the shared oracle id
            out += [x for x in BYID.get(c['scryfall_oracle_id'], []) if x is not c]
        return out
    return [DB[p.lower()] for p in name.split(' // ') if p.lower() in DB]
BYID = defaultdict(list)
for c in DB.values(): BYID[c['scryfall_oracle_id']].append(c)

BASIC = {'Plains','Island','Swamp','Mountain','Forest'}
def table(code):
    out, missing = {}, []
    for n in names(code):
        fs = faces(n)
        if not fs: missing.append(n); continue
        b = Counter()
        for f in fs: b += blocks(f)
        if 'Basic' in fs[0]['card_type'].get('supertypes', []): b = Counter()
        out[n] = b
    return out, missing

def coverage(cards, order, ns):
    return {n: sum(all(b in set(order[:n]) for b in bl) for bl in cards.values()) for n in ns}

def greedy(cards):
    have, order = set(), []
    left = {n: set(b) for n, b in cards.items()}
    while True:
        need = [(len(s - have), n) for n, s in left.items() if s - have]
        if not need: return order
        # cheapest unlock: score each missing-set by cards unlocked per block
        best = None
        for s in {frozenset(s - have) for s in left.values() if s - have}:
            if len(s) > 3 and best: continue
            g = sum((x - have) <= s for x in left.values() if x - have) / len(s)
            if best is None or g > best[0]: best = (g, sorted(s))
        order += best[1]; have |= set(best[1])

CODE = {'effect','trigger','static','keyword','cost','replacement','modification'}
def coarse(bl):
    """Only what needs its own piece of code: drops filters, targets, quantities, conditions, durations; merges near-twins."""
    out = set()
    for f, n in bl:
        if f == 'misc' and (n in ('modal','planeswalker','class','saga','free cast') or n.startswith(('token:','layout:'))): out.add((f, n))
        if f not in CODE: continue
        if f == 'effect': n = n.split(':')[0]
        if f == 'modification':
            n = {'AddPower':'+P/T','AddToughness':'+P/T','AddDynamicPower':'+P/T','AddDynamicToughness':'+P/T','SetPower':'set P/T','SetToughness':'set P/T',
                 'SetDynamicPower':'set P/T','SetDynamicToughness':'set P/T'}.get(n, n)
        if (f, n) in (('static','Continuous'), ('effect','GenericEffect')): continue     # wrappers: what they do is the modification
        out.add((f, n))
    return out

if __name__ == '__main__':
    T = {c: table(c) for c in ('fdn', 'dsk', 'khm')}
    for c, (t, m) in T.items(): print(c, len(t), 'cards; missing', m)
    F = T['fdn'][0]
    freq = Counter(b for bl in F.values() for b in bl)
    fam = Counter(b[0] for b in freq)
    print('\nFDN: distinct blocks', len(freq), dict(fam))
    single = [b for b, n in freq.items() if n == 1]
    print('used by one card only:', len(single), dict(Counter(b[0] for b in single)))
    KW = {'keyword'}
    vanilla = [n for n, b in F.items() if not b]; kw = [n for n, b in F.items() if b and all(x[0] in KW for x in b)]
    print('no text or basic land:', len(vanilla), '; keywords only:', len(kw))
    order = [b for b, _ in sorted(freq.items(), key=lambda x: (-x[1], x[0]))]
    g = greedy(F)
    ns = (0, 20, 40, 60, 80, 100, 120, 150, 200, len(freq))
    print('covered, most common first :', coverage(F, order, ns)); print('covered, best order (greedy):', coverage(F, g, ns))
    if '--list' in sys.argv:
        for f in fam: print('\n', f, '; '.join(f'{b[1]} {n}' for b, n in freq.most_common() if b[0] == f))
    # weight by what is really played (human decks)
    pairs = None
    decks = []
    for i, line in enumerate(open(R + 'data.nosync/human/fdn-decks.jsonl')):
        if i >= 20000: break
        decks.append(json.loads(line)['deck'])
    print('\nhuman decks read', len(decks), 'mean size', sum(map(len, decks)) / len(decks))
    for label, o in (('most common', order), ('greedy', g)):
        for n in (20, 40, 80, 120, 150, 200):
            S = set(o[:n]); ok = {c for c, b in F.items() if set(b) <= S}
            slots = tot = clean = 0
            for d in decks:
                nb = [c for c in d if c not in BASIC]; tot += len(nb); u = sum(c in ok for c in nb); slots += u; clean += u == len(nb)
            p = clean / len(decks)
            print(f'  {label:11} top {n:3}: cards {len(ok)}/286, nonbasic slots {slots/tot:.3f}, decks fully covered {p:.4f}, both decks {p*p:.5f}')
    # rarity
    C = {n: coarse(b) for n, b in F.items()}
    cf = Counter(b for bl in C.values() for b in bl); co = [b for b, _ in sorted(cf.items(), key=lambda x: (-x[1], x[0]))]; cg = greedy(C)
    print('\nCOARSE (own code only): distinct', len(cf), dict(Counter(b[0] for b in cf)), 'used once', sum(n == 1 for n in cf.values()))
    print('covered, most common first :', coverage(C, co, ns)); print('covered, greedy            :', coverage(C, cg, ns))
    print('top 40:', '; '.join(f'{b[0]}:{b[1]} {cf[b]}' for b in co[:40]))
    # on the battlefield: a permanent whose own enters/cast parts are over
    import random; rnd = random.Random(1)
    for n in (20, 40, 60, 80, 100, 120, len(cf)):
        S = set(cg[:n]); ok = {c for c, b in C.items() if b <= S}
        sl = [sum(c in ok for c in d if c not in BASIC) / max(1, sum(c not in BASIC for c in d)) for d in decks]
        full = sum(x == 1 for x in sl) / len(sl)
        def board(k):
            hit = 0
            for _ in range(20000):
                a, b = rnd.choice(decks), rnd.choice(decks)
                x = [c for c in a if c not in BASIC]; y = [c for c in b if c not in BASIC]
                hit += all(c in ok for c in rnd.sample(x, k) + rnd.sample(y, k))
            return hit / 20000
        print(f'  coarse greedy top {n:3}: cards {len(ok)}, slots {sum(sl)/len(sl):.3f}, whole deck {full:.4f}, both {full*full:.4f}; 2+2 random cards all covered {board(2):.3f}, 4+4 {board(4):.3f}, 6+6 {board(6):.3f}')
    for a in ('dsk', 'khm'):
        A = {n: coarse(b) for n, b in T[a][0].items()}; k = set(cf); k2 = k | {b for bl in T['dsk'][0].values() for b in coarse(bl)}
        for lab, kk in (('FDN', k), ('FDN+DSK', k2)):
            if a == 'dsk' and lab != 'FDN': continue
            dist = {b for bl in A.values() for b in bl}; occ = [b for bl in A.values() for b in bl]
            print(f'  coarse {a} given {lab}: distinct {len(dist & kk)}/{len(dist)}, uses {sum(b in kk for b in occ)/len(occ):.3f}, cards needing nothing new {sum(bl <= kk for bl in A.values())}/{len(A)}')
    # reuse by other sets
    print()
    def reuse(a, known, label):
        cards = T[a][0]; k = set(known)
        dist = {b for bl in cards.values() for b in bl}; occ = [b for bl in cards.values() for b in bl]
        full = sum(set(bl) <= k for bl in cards.values()); miss = Counter(b for bl in cards.values() for b in bl if b not in k)
        print(f'{a} given {label}: distinct {len(dist & k)}/{len(dist)} = {len(dist & k)/len(dist):.2f}; uses {sum(b in k for b in occ)}/{len(occ)} = {sum(b in k for b in occ)/len(occ):.2f}; cards needing nothing new {full}/{len(cards)}; new blocks {len(dist-k)}')
        print('   most used new:', '; '.join(f'{b[0]}:{b[1]} {n}' for b, n in miss.most_common(22)))
    setb = lambda c: {b for bl in T[c][0].values() for b in bl}
    reuse('dsk', setb('fdn'), 'FDN'); reuse('khm', setb('fdn'), 'FDN'); reuse('khm', setb('fdn') | setb('dsk'), 'FDN+DSK')
    awk = sorted(((sum(1 for b in bl if freq[b] == 1), n, [f'{b[0]}:{b[1]}' for b in bl if freq[b] == 1]) for n, bl in F.items()), reverse=True)
    print('\nawkward (blocks no other FDN card uses):', sum(a[0] > 0 for a in awk), 'cards;', sum(a[0] > 1 for a in awk), 'with 2+')
    for a in awk[:45]: print('  ', a[0], a[1], a[2])
    json.dump({c: {n: [f'{b[0]}:{b[1]}' for b in bl] for n, bl in t.items()} for c, (t, _) in T.items()}, open(os.path.join(HERE, 'blocks.json'), 'w'))
