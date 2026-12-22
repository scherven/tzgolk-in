"""Estimate: how often would a small simulator that knows N pieces of FDN rules cover a whole look-ahead position?
Position = one spell being cast + k permanents a side, all drawn at random from human FDN decks. Permanents only count what still
matters once they are on the table (their own 'enters' trigger, 'enters with' replacement and casting costs are over)."""
import json, random
from collections import Counter
import count_blocks as cb
F, _ = cb.table('fdn')
decks = [[c for c in json.loads(l)['deck'] if c not in cb.BASIC] for _, l in zip(range(20000), open(cb.R + 'data.nosync/human/fdn-decks.jsonl'))]
use = Counter(c for d in decks for c in d); allc = sum(use.values())
full = {n: cb.coarse(b) for n, b in F.items()}
def table_part(name):
    c = json.loads(json.dumps(cb.DB[name.lower()]))
    c['triggers'] = [t for t in c.get('triggers') or [] if not (t.get('mode') == 'ChangesZone' and t.get('destination') == 'Battlefield' and (t.get('valid_card') or {}).get('type') == 'SelfRef')]
    c['replacements'] = [r for r in c.get('replacements') or [] if not (r.get('event') == 'Moved' and r.get('destination_zone') == 'Battlefield' and (r.get('valid_card') or {}).get('type') == 'SelfRef')]
    c['additional_cost'] = None; c['mana_cost'] = None; c['keywords'] = [k for k in c['keywords'] if cb.head(k) not in ('Flash', 'Kicker', 'Flashback', 'Affinity')]
    c['static_abilities'] = [s for s in c.get('static_abilities') or [] if cb.head(s.get('mode')) != 'ModifyCost']
    return cb.coarse(cb.blocks(c))
perm = {n for n in F if not set(cb.DB[n.lower()]['card_type']['core_types']) & {'Instant', 'Sorcery'}}
tab = {n: table_part(n) for n in perm}
spell = {n: b for n, b in full.items() if 'Land' not in cb.DB[n.lower()]['card_type']['core_types']}
# order: usefulness by real play, most weighted card copies first, cheapest unlock
def order():
    have, out = set(), []
    need = {(n, 's'): b for n, b in spell.items()} | {(n, 't'): b for n, b in tab.items()}
    while True:
        rest = {k: b - have for k, b in need.items() if b - have}
        if not rest: return out
        best = max({frozenset(b) for b in rest.values()}, key=lambda s: sum(use[k[0]] for k, b in rest.items() if b <= s) / len(s))
        out += sorted(best); have |= best
O = order(); rnd = random.Random(2); print('pieces', len(O))
print('first 40:', '; '.join(f'{a}:{b}' for a, b in O[:40]))
P = [[c for c in d if c in perm and 'Land' not in cb.DB[c.lower()]['card_type']['core_types']] for d in decks]; S = [[c for c in d if c in spell] for d in decks]
for n in (20, 40, 60, 80, 100, len(O)):
    K = set(O[:n]); okS = {c for c, b in spell.items() if b <= K}; okT = {c for c, b in tab.items() if b <= K}
    r = []
    for k in (1, 2, 3, 5):
        hit = 0
        for _ in range(20000):
            i, j = rnd.randrange(len(decks)), rnd.randrange(len(decks))
            if min(len(P[i]), len(P[j])) < k: continue
            hit += rnd.choice(S[i]) in okS and all(c in okT for c in rnd.sample(P[i], k) + rnd.sample(P[j], k))
        r.append(f'{k}+{k}: {hit/20000:.2f}')
    print(f'{n:3} pieces: spells {sum(use[c] for c in okS)/sum(use[c] for c in spell):.2f} of copies, permanents on the table {sum(use[c] for c in okT)/sum(use[c] for c in tab):.2f}; spell + board all covered', ', '.join(r))
