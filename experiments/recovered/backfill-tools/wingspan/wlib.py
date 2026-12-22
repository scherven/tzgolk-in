"""Helpers for building the Wingspan experiment records (backfill)."""
import json, glob, os, re, shutil

REPO = '/Users/simonchervenak/Documents/GitHub/tzgolk-in'
W = REPO + '/wingspan'
D = W + '/data.nosync'
EXP = REPO + '/experiments'
LOG = D + '/experiments/log.jsonl'

E = {}
for _l in open(LOG):
    _d = json.loads(_l)
    E[_d['id']] = _d


def short(s):
    s = str(s)
    s = re.sub(r'/Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan/', '', s)
    s = re.sub(r'data(\.nosync)?/experiments/tier1/([^/]+)/([^/]+)/s1/net\.safetensors', r'<\2:\3>', s)
    s = re.sub(r'data(\.nosync)?/experiments/tier1/reference/ref\.safetensors', '<ref>', s)
    return s.replace('|', '\\|')


def f(x, nd=3):
    if x is None or x == '':
        return ''
    if isinstance(x, float):
        return f'{x:.{nd}f}'.rstrip('0').rstrip('.') if abs(x) < 1000 else f'{x:.0f}'
    return str(x)


def pm(v, c, nd=3):
    if v is None:
        return ''
    if c is None or c == '':
        return f(v, nd)
    return f'{f(v, nd)} ± {f(c, nd)}'


def arena_table(ids):
    rows = ['| entry | candidate | baseline | utility ± 95% | win share ± 95% | centred pts ± 95% | blocks (games) | decision |',
            '|---|---|---|---|---|---|---|---|']
    for i in ids:
        e = E[i]; s = e.get('summary') or {}
        dec = e['decision'] + (f" (rule: {e['rule']})" if 'rule' in e else '')
        rows.append(f"| `{i}` | `{short(e['flag'])}` | `{short(e['baseline'])}` | {pm(s.get('utility', e['result']), s.get('utility_ci95', e['ci']))} | "
                    f"{pm(s.get('win_share'), s.get('win_share_ci95'))} | {pm(s.get('centred_score'), s.get('centred_score_ci95'), 2)} | "
                    f"{s.get('blocks', e.get('n',''))} ({s.get('games','')}) | {dec} |")
    return '\n'.join(rows)


def tier1_table(ids):
    rows = ['| entry | flag | metric | result (mean ± 95%) | per seed | panel utility | threshold | decision |',
            '|---|---|---|---|---|---|---|---|']
    for i in ids:
        e = E[i]
        ps = ', '.join(f(x, 4) for x in (e.get('per_seed') or []))
        rows.append(f"| `{i}` | {('`'+short(e['flag'])+'`') if e['flag'] else '—'} | {e['metric']} | {pm(e['result'], e['ci'], 4)} | {ps} | {f(e.get('panel_utility'), 3)} | {e['threshold']} | {e['decision']} |")
    return '\n'.join(rows)


def heur_table(ids):
    rows = ['| entry | table | candidate mean pts ± 95% | table mean | win share ± 95% | games |', '|---|---|---|---|---|---|']
    for i in ids:
        e = E[i]
        rows.append(f"| `{i}` | {e['hypothesis']} | {pm(e['result'], e['ci'], 2)} | {f(e.get('table_mean_score'), 2)} | {pm(e.get('win_share'), e.get('win_share_ci95'))} | {e.get('games','')} |")
    return '\n'.join(rows)


def entry_block(ids):
    """Plain dump of the logged fields of free-form explog entries."""
    out = []
    for i in ids:
        e = E[i]
        out.append(f"- **`{i}`** (logged {e['when']}): hypothesis: {e['hypothesis'] or '—'}. Flag/setup: `{short(e['flag'])}`. "
                   f"Baseline: {short(e['baseline']) or '—'}. Metric: {e['metric'] or '—'}. Result: **{e['result']}**"
                   f"{(' ± ' + f(e['ci'])) if e['ci'] not in (None, '') else ''}"
                   f"{(', n ' + f(e['n'])) if e.get('n') not in (None, '') else ''}. Threshold: {e['threshold'] or 'none'}. "
                   f"Decision: **{e['decision'] or '—'}**." + (f" Note: {short(e['note'])}" if e.get('note') else ''))
    return '\n'.join(out)


def commits(ids):
    cs = sorted({(E[i]['commit'][:7], tuple(E[i].get('dirty') or [])) for i in ids})
    out = []
    for c, d in cs:
        out.append(f"`{c}`" + (f" (plus uncommitted changes then in: {', '.join(x.replace('wingspan/','') for x in d)})" if d else ''))
    return '; '.join(out)


def ladder_table(run, from_gen=1):
    d = f'{D}/runs/{run}'
    L = [json.loads(l) for l in open(f'{d}/ledger.jsonl')]
    xa = {}
    for fn in glob.glob(f'{d}/xarena/gen*.summary.json'):
        xa[int(os.path.basename(fn)[3:7])] = json.load(open(fn))
    rows = ['| gen | finished | accepted | vs rollout: win share | vs rollout: points | vs their net: margin ± 95% (100 games) | their/our score |',
            '|---|---|---|---|---|---|---|']
    for e in L:
        g = e['gen']
        if g < from_gen:
            continue
        a = e.get('anchor') or {}
        x = xa.get(g)
        xm = f"{x['our_margin'][0]:+.1f} ± {x['our_margin'][1]:.1f}" if x else ''
        sc = f"{x['their_mean_score']:.1f} / {x['our_mean_score']:.1f}" if x else ''
        rows.append(f"| {g} | {e.get('when','')[:16]} | {'yes' if e.get('accepted') else 'no'} | {f(a.get('win_share'),3)} | {f(a.get('points_vs_baseline'),2)} | {xm} | {sc} |")
    return '\n'.join(rows)


def ppo_curve(runs, binsize, games_per_iter=None, last=None):
    data = {}
    for r in runs:
        pts = []
        for fn in glob.glob(f'{D}/runs/{r}/eval/i*.summary.json'):
            it = int(os.path.basename(fn)[1:6]); s = json.load(open(fn))
            if last and it > last:
                continue
            if 'our_margin' in s:
                pts.append((it, s['our_margin'][0]))
            else:
                pts.append((it, s['points_vs_baseline']))
        data[r] = pts
    mx = max(it for r in runs for it, _ in data[r])
    rows = ['| iterations | ' + ' | '.join(runs) + ' |', '|---|' + '---|' * len(runs)]
    b = 0
    while b <= mx:
        cells = []
        for r in runs:
            v = [m for it, m in data[r] if b < it <= b + binsize]
            cells.append(f"{sum(v)/len(v):+.1f} ({len(v)})" if v else '')
        if any(cells):
            rows.append(f'| {b}–{b+binsize} | ' + ' | '.join(cells) + ' |')
        b += binsize
    return '\n'.join(rows)


def write(rec):
    rid = f"{rec['date']}-{rec['slug']}"
    d = f'{EXP}/{rid}'
    if os.path.exists(d + '/README.md') and not rec.get('overwrite_ok'):
        txt = open(d + '/README.md').read()
        if 'wingspan-backfill' not in txt:
            raise SystemExit(f'{d} exists and is not ours')
    os.makedirs(d, exist_ok=True)
    for sub in ('code', 'results'):
        os.makedirs(f'{d}/{sub}', exist_ok=True)
    for src, name, why in rec.get('code', []):
        dst = f'{d}/code/{name}'
        body = open(src).read()
        ext = os.path.splitext(name)[1]
        rel = src.replace(REPO + '/', '')
        hdr = f"recovered verbatim from {rel} ({why}); never committed; copied by the 2026-12-21 Wingspan backfill"
        if ext in ('.py', '.sh'):
            if body.startswith('#!'):
                first, rest = body.split('\n', 1)
                body = first + '\n# ' + hdr + '\n' + rest
            else:
                body = '# ' + hdr + '\n' + body
        open(dst, 'w').write(body)
    for item in rec.get('results', []):
        src, name = item if isinstance(item, tuple) else (item, os.path.basename(item))
        if os.path.getsize(src) < 1_000_000:
            shutil.copyfile(src, f'{d}/results/{name}')
    for sub in ('code', 'results'):
        if not os.listdir(f'{d}/{sub}'):
            open(f'{d}/{sub}/.gitkeep', 'w').close()
        elif os.path.exists(f'{d}/{sub}/.gitkeep') and len(os.listdir(f'{d}/{sub}')) > 1:
            os.remove(f'{d}/{sub}/.gitkeep')
    fm = [('id', rid), ('title', rec['title']), ('area', 'wingspan'), ('kind', rec['kind']), ('status', rec['status']),
          ('started', rec['started']), ('ended', rec['ended']), ('machine', rec.get('machine', 'mac')),
          ('asked_by', rec['asked_by']), ('recorded', rec['recorded']),
          ('related', '[' + ', '.join(rec.get('related', [])) + ']')]
    body = '---\n' + '\n'.join(f'{k}: {v}' for k, v in fm) + '\n---\n\n'
    body += '<!-- wingspan-backfill -->\n\n'
    for sec, key in (('Question', 'question'), ('Setup', 'setup'), ('Decision rule', 'rule'), ('Results', 'results_md'),
                     ('Verdict', 'verdict'), ('Next', 'next'), ('Sources', 'sources')):
        body += f'## {sec}\n\n{rec[key].strip()}\n\n'
    open(d + '/README.md', 'w').write(body)
    return rid
