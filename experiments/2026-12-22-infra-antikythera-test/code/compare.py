"""Compare the results of one card played in the same position in two engines. python3 -I compare.py AKY.jsonl PHASE.jsonl [CARD]"""
import json, sys, re, collections
def load(f): return {(r['place'], r['card']): r for r in map(json.loads, open(f))}
a, b = load(sys.argv[1]), load(sys.argv[2])
def norm(l):
    l = re.sub(r'^over, .*?\| ', 'over | ', l)
    l = re.sub(r'\b([01])[^,|]*? (?=\d+/\d+)', lambda m: m.group(0), l)
    return l.lower()
kinds = collections.defaultdict(list)
for k in sorted(set(a) | set(b)):
    x, y = a.get(k), b.get(k)
    if not x or not y: kinds['missing'].append(k); continue
    if 'error' in x or 'error' in y: kinds['error ' + str((x.get('error'), y.get('error')))[:80]].append(k); continue
    p, q = set(map(norm, x['leaves'])), set(map(norm, y['leaves']))
    if not p and not q: kinds['nothing to play in either'].append(k)
    elif p == q: kinds['same'].append(k)
    elif x['cut'] or y['cut']: kinds['cut short, ' + ('some shared' if p & q else 'none shared')].append(k)
    elif p < q: kinds['phase has more'].append(k)
    elif q < p: kinds['antikythera has more'].append(k)
    else: kinds['differ, ' + ('some shared' if p & q else 'none shared')].append(k)
for t, v in sorted(kinds.items(), key=lambda t: -len(t[1])):
    print(f'{t}: {len(v)}', collections.Counter(p for p, _ in v))
    if t not in ('same', 'nothing to play in either') and len(sys.argv) < 4: print('   ', '; '.join(f'{c} ({p})' for p, c in v[:200]))
if len(sys.argv) > 3:
    for k in a:
        if k[1] == sys.argv[3]:
            p, q = set(map(norm, a[k].get('leaves', []))), set(map(norm, b[k].get('leaves', [])))
            print('==', k, 'aky', len(p), 'phase', len(q), 'shared', len(p & q), a[k].get('problems'), b[k].get('problems'))
            for t in sorted(p - q)[:6]: print('  AKY   ', t)
            for t in sorted(q - p)[:6]: print('  PHASE ', t)
