"""The whole test: positions, both engines, what differs, shrunk and grouped (README.md beside this file).

python3 -I diff.py run DIR N SEED [--threads 4] [--cards FILE] [--skip FILE] [--ignore FILE] [--each 1] [--rounds 9]   -> DIR/pos.jsonl lead.jsonl diff.jsonl small.jsonl report.md
python3 -I diff.py report DIR [--ignore FILE]           groups again from DIR/small.jsonl
python3 -I diff.py show FILE.jsonl ID                    every edge of one position in both engines
python3 -I diff.py one DIR ID                            the shrunk position of one group, written to DIR/one.jsonl, and shown"""
import argparse, collections, copy, json, os, re, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, '../../../..'))
sys.path.insert(0, HERE)
import generate
PHASE = os.environ.get('PHASE_PLAY', os.path.join(REPO, 'mtg/target.nosync/release/examples/phase_play'))
AKY = os.environ.get('AKY_PLAY', os.path.join(REPO, 'mtg/data.nosync/engines/target/release/aky-play'))
BASICS = generate.BASICS


def read(f): return [json.loads(l) for l in open(f)]
def write(f, rows):
    with open(f, 'w') as o:
        for r in rows: o.write(json.dumps(r) + '\n')

def both(pos, stem, threads):
    """Plays the positions in both engines. Returns (leads by id, differences by id)."""
    write(stem + 'pos.jsonl', pos)
    env = dict(os.environ, PHASE_ROOT=os.path.join(REPO, 'mtg/phase.nosync'))
    for c in ([PHASE, stem + 'pos.jsonl', stem + 'lead.jsonl', str(threads)], [AKY, stem + 'pos.jsonl', stem + 'lead.jsonl', stem + 'diff.jsonl', str(threads)]):
        r = subprocess.run(c, env=env, stderr=subprocess.PIPE, text=True)
        print('  ' + r.stderr.strip().split('\n')[-1], flush=True)
        if r.returncode: sys.exit(f'{c[0]} failed: {r.stderr[-800:]}')
    d = collections.defaultdict(list)
    for x in read(stem + 'diff.jsonl'): d[x['id']].append(x)
    return d

# ---- what kind of difference ----
def action(d):
    """The play a difference belongs to, without who attacks and blocks."""
    l = d['label']
    if d['what'].startswith('option'):
        return re.sub(r' after attack .*', '', re.sub(r'attack with .*?, at ', 'at ', l)) if 'answers' not in l else 'answers'
    if d.get('kind') == 'combat': return 'combat' + ''.join(re.findall(r'( , at \w+ .*)$', l))
    return l

def name(f):
    """The card a fact is about."""
    m = re.match(r'^[01](.*?)(?: owned by other)?(?: token)? [ACELP]*:', f)
    return m.group(1) if m else f.split(' ')[0].rstrip('01,')

ASIDE = ('payment', 'random cards', 'random', 'damage split', 'search cut short in A')
def cls(w): return 'both differ' if w.startswith('both') else w
def key(d):
    a = action(d) if d['what'] not in ('start differs', 'phase error', 'aky error', 'aky panic') else ''
    if d['what'].startswith('option'):
        names_ = tuple(sorted({re.sub(r'^\d+ times ', '', x).split(':')[0] for x in d.get('a', []) + d.get('p', [])}))[:3]
        return (d['what'], d.get('kind'), a, names_)
    if d['what'] in ('start differs',): return (d['what'], tuple(sorted({name(x) for x in d['a'] + d['p']})))
    return (cls(d['what']), d.get('kind'), a, tuple(d.get('sig', [])) or str(d.get('a') or d.get('p'))[:80])

def nonland(p):
    return [x['name'] for s in p['players'] for x in s['board'] if x['name'] not in BASICS]
def size(p):
    return sum(3 * len([b for b in s['board'] if b['name'] not in BASICS]) + len(s['board']) + 2 * len(s['hand']) + 2 * len(s['graveyard']) + len(s['library']) / 4 for s in p['players']) + 4 * len(p['stages'])

# ---- shrinking ----
def aim(p, leads, d):
    """The position with only the way to this one difference."""
    p = copy.deepcopy(p)
    for s in p['players']:
        for i, b in enumerate(s['board']): b['key'] = f"{id(s)}:{i}"
    for s in p['players']:
        for b in s['board']:
            if b.get('attach'): b['on'] = p['players'][b['attach'][0]]['board'][b['attach'][1]]['key']
            b.pop('attach', None)
    if d.get('run') is None:
        p['stages'] = p['stages'][:1]
        return p
    runs = leads[p['id']]['runs']
    r, e = d['run'], None
    e = next((x for x in runs[r]['edges'] if x['label'] == d['label']), None)
    if d['what'].startswith('option'):
        n = d['label'].split(' after ', 1)[-1]
        e = next((x for x in runs[r]['edges'] if x['label'] == n or x['label'].startswith(n)), None)
        if d['label'].startswith('answers to '): e = {'label': d['label'][11:]}
        elif d['label'].startswith('at ') or d['label'] in ('plays', 'attackers'): e = e or {'label': ''}
    way = []
    while True:
        run = runs[r]
        e = e or {'label': ''}
        only = {'play': e['label'].split(' / ')[0], 'attack': e.get('attack') or [], 'block': e.get('block') or [], 'trick': e.get('trick')}
        st = {'kind': run['kind'], 'trick': run['trick']}
        if not (d['what'].startswith('option') and not way and d['label'] in ('plays', 'attackers')): st['only'] = only
        way.insert(0, st)
        if not run['parent']: break
        r, k, _ = run['parent']
        e = runs[r]['edges'][k]
    p['stages'], p['keep'] = way, 3
    return p

def final(p):
    """Keys back to places."""
    p = copy.deepcopy(p)
    for s in p['players']:
        s['board'] = [b for b in s['board'] if 'on' not in b or any(b['on'] == h['key'] for z in p['players'] for h in z['board']) or b.pop('loose', None)]
    at = {b['key']: [k, i] for k, s in enumerate(p['players']) for i, b in enumerate(s['board'])}
    for s in p['players']:
        for b in s['board']:
            if b.get('on') in at: b['attach'] = at[b['on']]
            b.pop('on', None); b.pop('key', None)
    return p

def moves(p):
    """Single simplifications, as (name, function on a position)."""
    out = []
    def add(n, f): out.append((n, f))
    for k in (0, 1):
        s = p['players'][k]
        for b in s['board']:
            q = b['key']
            def drop(p, k=k, q=q): p['players'][k]['board'] = [b for b in p['players'][k]['board'] if b['key'] != q]
            if b['name'] in BASICS: continue
            add(f'drop {k} {q}', drop)
            for f in ('tapped', 'counters'):
                if b.get(f):
                    def clear(p, k=k, q=q, f=f):
                        for b in p['players'][k]['board']:
                            if b['key'] == q: b.pop(f, None)
                    add(f'{f} {k} {q}', clear)
        for z in ('hand', 'graveyard'):
            for n in sorted(set(s[z])):
                def less(p, k=k, z=z, n=n):
                    if n in p['players'][k][z]: p['players'][k][z].remove(n)
                add(f'{z} {k} {n}', less)
            if len(s[z]) > 1: add(f'{z} {k} all', lambda p, k=k, z=z: p['players'][k].__setitem__(z, []))
        L = s['library']
        if any(n not in BASICS for n in L): add(f'plain library {k}', lambda p, k=k: p['players'][k].__setitem__('library', ['Plains'] * 12))
        if len(L) > 5: add(f'short library {k}', lambda p, k=k: p['players'][k].__setitem__('library', p['players'][k]['library'][:5]))
        if s['life'] != 20: add(f'life {k}', lambda p, k=k: p['players'][k].__setitem__('life', 20))
        lands = [b for b in s['board'] if b['name'] in BASICS]
        def cut(n):
            def f(p, k=k):
                c = collections.Counter(); keep = []
                for b in p['players'][k]['board']:
                    if b['name'] in BASICS:
                        c[b['name']] += 1
                        if c[b['name']] > n: continue
                        b.pop('tapped', None)
                    keep.append(b)
                p['players'][k]['board'] = keep
            return f
        if lands:
            add(f'no lands {k}', cut(0))
            if len(lands) > 5: add(f'five lands {k}', cut(1))
            for x in BASICS:
                if any(b['name'] == x for b in lands):
                    def none(p, k=k, x=x): p['players'][k]['board'] = [b for b in p['players'][k]['board'] if b['name'] != x]
                    add(f'no {x} {k}', none)
    for i, st in enumerate(p['stages']):
        o = st.get('only') or {}
        for z in ('attack', 'block'):
            for j in range(len(o.get(z) or [])):
                def one(p, i=i, z=z, pair=o[z][j]):
                    v = p['stages'][i]['only'][z]
                    if pair in v: v.remove(pair)
                add(f'{z} {i} {j}', one)
    if len(p['stages']) > 1: add('first stage', lambda p: p['stages'].pop(0))
    return out

def shrink(cases, stem, threads, rounds):
    """cases: {case: (position, key)}. All cases side by side, one batch a round."""
    best = {c: p for c, (p, _) in cases.items()}
    todo = {c: None for c in cases}
    last = {}
    for r in range(rounds):
        batch, what = [], []
        for c in todo:
            ms = moves(best[c])
            tries = []
            if last.get(c):          # what worked alone: all of it, then halves
                w = [m for m in ms if m[0] in last[c]]
                tries += [w[i:i + n] for n in {len(w), (len(w) + 1) // 2, (len(w) + 3) // 4} if n > 1 for i in range(0, len(w), n)]
            else:
                tries += [[m] for m in ms]
                if r == 0: tries.append([])
            for t in tries:
                p = copy.deepcopy(best[c])
                try:
                    for _, f in t: f(p)
                except Exception: continue
                if not p['stages']: continue
                q = final(p); q['id'] = len(batch)
                batch.append(q); what.append((c, [m[0] for m in t], p))
        if not batch: break
        print(f'round {r + 1}: {len(todo)} cases, {len(batch)} positions', flush=True)
        d = both(batch, stem, threads)
        good = collections.defaultdict(list)
        for i, (c, t, p) in enumerate(what):
            if any(key(x) == cases[c][1] for x in d.get(i, [])): good[c].append((t, p))
        for c in list(todo):
            g = good.get(c, [])
            if last.get(c):
                if g: best[c] = max(g, key=lambda x: len(x[0]))[1]
                last[c] = None
                if not g:
                    # Together they don't work: the best alone.
                    best[c] = todo[c]
            else:
                alone = [x for x in g if len(x[0]) == 1]
                if r == 0 and not any(not x[0] for x in g) and not alone:
                    del todo[c]; continue       # not found again on its own way
                if not alone: del todo[c]; continue
                last[c] = {x[0][0] for x in alone}
                todo[c] = min((x[1] for x in alone), key=size)
                if len(alone) == 1: best[c] = alone[0][1]; last[c] = None
        if not todo: break
    return {c: final(p) for c, p in best.items()}

# ---- report ----
def cards_of(p):
    """The cards left in a shrunk position."""
    out = set()
    for s in p['players']:
        out |= {b['name'] for b in s['board'] if b['name'] not in BASICS} | set(s['hand']) - set(BASICS) | {n for n in s['graveyard'] if n not in BASICS}
        if any(n not in BASICS for n in s['library']): out.add('(library)')
    return out

def ignored(f):
    """Lines "TEXT", "KIND | TEXT" or "KIND | TEXT | CARDS" (see known)."""
    if not f: return []
    out = []
    for l in open(f):
        l = l.split('#')[0].strip()
        if l: out.append(tuple(x.strip() for x in l.split('|', 2)) if '|' in l else ('', l))
    return out

def describe(p):
    out = []
    act = p['active']
    for k, s in enumerate(p['players']):
        lands = collections.Counter(b['name'] + (' tapped' if b.get('tapped') else '') for b in s['board'] if b['name'] in BASICS)
        rest = [b['name'] + (' (tapped)' if b.get('tapped') else '') + (f" {b['counters']}" if b.get('counters') else '') + (f" on {p['players'][b['attach'][0]]['board'][b['attach'][1]]['name']}" if b.get('attach') else '') for b in s['board'] if b['name'] not in BASICS]
        lib = s['library'] if any(n not in BASICS for n in s['library']) else f"{len(s['library'])} basics"
        out.append(f"P{k}{' (active)' if k == act else ''} life {s['life']}; field: {', '.join(rest) or '-'}; lands: {', '.join(f'{n} {l}' for l, n in lands.items()) or '-'}; hand: {', '.join(s['hand']) or '-'}; graveyard: {', '.join(s['graveyard']) or '-'}; library: {lib}")
    return out

def known(d, ign, pos=None):
    """The first line of --ignore that a difference fits: "KIND | TEXT", KIND the start of its class, TEXT in its play, facts or kinds of choice.
    "KIND | TEXT | CARDS": also all of these cards (with ";" between) are in the shrunk position. Asked only for shrunk ones: a large position holds them by chance."""
    t = ' '.join([d['label']] + d.get('kinds', []) + d.get('a', []) + d.get('p', []))
    return next((i for i in ign if d['what'].startswith(i[0]) and i[1] in t and (len(i) < 3 or pos and {x.strip() for x in i[2].split(';')} <= set(cards_of(pos)))), None)

def report(small, out, ignore, head):
    groups = collections.defaultdict(list)
    for x in small: groups[(cls(x['diff']['what']), tuple(sorted(cards_of(x['pos']))) , action(x['diff']) if x['diff'].get('kind') else '')].append(x)
    ign = ignored(ignore)
    skipped = collections.Counter()
    lines = []
    order = collections.Counter({g: sum(x['count'] for x in v) for g, v in groups.items()})
    shown = 0
    for g, n in order.most_common():
        v = min(groups[g], key=lambda x: size(x['pos']))
        d = v['diff']
        t = [f"### {shown + 1}. {', '.join(g[1]) or '(no cards)'}: {d['what']}, {action(d) if d.get('kind') else ''}", '', f"Seen {n} times; position {v['case']}, id {v['id']}. Stages: {', '.join(s['kind'] + (' (' + s['only']['play'].split(' > ')[0][:60] + ')' if s.get('only', {}).get('play') else '') for s in v['pos']['stages'])}. Choices: {', '.join(d.get('kinds', [])) or '-'}"]
        t += ['- ' + l for l in describe(v['pos'])]
        t.append(f"- {d.get('kind', '')}: {d['label']}")
        t += [f'- A: {x}' for x in d.get('a', [])[:6]] + [f'- P: {x}' for x in d.get('p', [])[:6]]
        if 'na' in d: t.append(f"- end positions: {d['common']} shared, {d['na']} only in A, {d['np']} only in P")
        body = '\n'.join(t)
        hit = known(d, ign, v['pos'])
        if hit: skipped[' | '.join(hit)] += n; continue
        shown += 1
        lines += [body, '']
    with open(out, 'w') as f:
        f.write(head + f'\n{shown} groups shown.' + (''.join(f'\n- known, left out: {k}: {n}' for k, n in skipped.most_common())) + '\n\n' + '\n'.join(lines))
    print(f'{shown} groups, {sum(skipped.values())} differences known; {out}')


def main():
    if sys.argv[1] == 'show':
        f, i = sys.argv[2], sys.argv[3]
        p = [x for x in read(f) if str(x['id']) == i]
        stem = os.path.join(os.path.dirname(os.path.abspath(f)), 'show-')
        both(p, stem, 1)
        subprocess.run([AKY, stem + 'pos.jsonl', stem + 'lead.jsonl', stem + 'diff.jsonl', '1', i])
        for d in read(stem + 'diff.jsonl'): print(json.dumps(d, indent=1))
        return
    if sys.argv[1] == 'one':
        d, i = sys.argv[2], int(sys.argv[3])
        x = next(x for x in read(os.path.join(d, 'small.jsonl')) if x['case'] == i)
        write(os.path.join(d, 'one.jsonl'), [x['pos']])
        sys.argv[1:] = ['show', os.path.join(d, 'one.jsonl'), str(x['pos']['id'])]
        return main()
    a = argparse.ArgumentParser(); a.add_argument('what'); a.add_argument('dir'); a.add_argument('n', type=int, nargs='?'); a.add_argument('seed', type=int, nargs='?')
    a.add_argument('--threads', type=int, default=4); a.add_argument('--cards', default=generate.CARDS); a.add_argument('--skip'); a.add_argument('--ignore'); a.add_argument('--focus'); a.add_argument('--long', nargs='?', const='2,4', type=lambda t: tuple(map(int, t.split(','))))
    a.add_argument('--each', type=int, default=4); a.add_argument('--rounds', type=int, default=12)
    a = a.parse_args()
    J = lambda f: os.path.join(a.dir, f)
    if a.what == 'report':
        head = open(J('head.txt')).read()
        return report(read(J('small.jsonl')), J('report.md'), a.ignore, head)
    os.makedirs(a.dir, exist_ok=True)
    cards, by = generate.pool(a.cards, a.skip)
    pos = [generate.position(generate.random.Random(f'{a.seed} {i}'), i, cards, by, focus=a.focus, long=a.long) for i in range(a.n)]
    t0 = time.time()
    d = both(pos, J(''), a.threads)
    t1 = time.time()
    leads = {x['id']: x for x in read(J('lead.jsonl'))}
    edges = sum(len(r['edges']) for l in leads.values() for r in l.get('runs', [])); ends = sum(len(e['leaves']) for l in leads.values() for r in l.get('runs', []) for e in r['edges'])
    kinds = collections.Counter(x['what'] for v in d.values() for x in v)
    ign = ignored(a.ignore); told = collections.Counter()
    for v in d.values():
        for x in list(v):
            k = known(x, ign)
            if k: told[' | '.join(k)] += 1; v.remove(x)
    # One difference for each key and position; the smallest positions of each key are shrunk.
    by_key = collections.defaultdict(list)
    for i, v in d.items():
        for k, x in {key(x): x for x in reversed(v)}.items(): by_key[k].append((size(pos[i]), i, x))
    cases = {}; info = {}
    # Choices that phase lists in part are counted, not shrunk.
    part = collections.Counter(); example = {}
    for k in [k for k in by_key if k[0].split(',')[0].split(' only')[0] in ASIDE or 'lists in part' in k[0]]:
        for _, i, x in by_key.pop(k): g = (x['what'] if 'lists in part' not in x['what'] else 'phase lists some') + ' (' + ', '.join(k for k in x['kinds'] if k in ('AssignCombatDamage', 'Divide', 'Surveil', 'Scry', 'ChooseReplacement', 'Edict')) + ')'; part[g] += 1; example.setdefault(g, (i, x['label'][:160]))
    for k, v in by_key.items():
        for _, i, x in sorted(v, key=lambda t: t[:2])[:a.each]:
            c = len(cases)
            cases[c] = (aim(pos[i], leads, x), k); info[c] = (i, x, len(v) if c == len(cases) - 1 else 0)
    def commit(r):
        g = lambda *x: subprocess.run(['git', '-C', os.path.join(REPO, 'mtg', r), *x], capture_output=True, text=True).stdout.strip()
        return g('rev-parse', '--short', 'HEAD') + (' with changes' if g('status', '--porcelain', '-uno') else '')
    versions = f"Antikythera folder at {commit('antikythera.nosync')}, phase folder at {commit('phase.nosync')} (the programs are as new as their last build: {', '.join(time.strftime('%m-%d %H:%M', time.localtime(os.path.getmtime(f))) for f in (AKY, PHASE))})."
    head = f"""# Differences between Antikythera (A) and phase (P)

{a.n} positions, seed {a.seed}, {len(d)} with a difference. {edges} plays, {ends} end positions in phase. Both engines: {t1 - t0:.0f} s with {a.threads} threads. {versions}
By kind, before grouping: {', '.join(f'{k} {n}' for k, n in kinds.most_common())}.
"""
    head += '\nNot looked at further:\n' + ''.join(f'- {n} times: {k}; e.g. position {example[k][0]}, {example[k][1]}\n' for k, n in part.most_common(12))
    if told: head += '\nKnown, left out:\n' + ''.join(f'- {n} times: {k}\n' for k, n in told.most_common())
    print(head, flush=True)
    small = shrink(cases, J('shrink-'), a.threads, a.rounds)
    # The difference as it is in the small position.
    last = []
    for c, p in small.items(): last.append(dict(p, id=c))
    d2 = both(last, J('small-'), a.threads)
    rows = []
    for c, p in small.items():
        x = next((x for x in d2.get(c, []) if key(x) == cases[c][1]), None)
        if x is None: p, x = pos[info[c][0]], info[c][1]
        rows.append({'case': c, 'id': info[c][0], 'count': info[c][2], 'pos': dict(p, id=c), 'diff': x})
    write(J('small.jsonl'), rows)
    open(J('head.txt'), 'w').write(head)
    report(rows, J('report.md'), a.ignore, head)
    print(f'{time.time() - t0:.0f} s in all')

if __name__ == '__main__': main()
