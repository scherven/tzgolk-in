"""Combat claims the engine refuted: combat.py SWEEP-COMBAT.jsonl CARD-DATA.json"""
import json, re, sys
from collections import Counter, defaultdict
cd = json.load(open(sys.argv[2])); claims = Counter(); bad = defaultdict(list); n = 0
for l in open(sys.argv[1]):
    try: r = json.loads(l)
    except ValueError: continue
    if not r.get('supported', True): continue
    n += 1; claims.update(r.get('claims', {}))
    for f in r.get('false', []): bad[(f[0], f[1])].append((r['card'], f[2:]))
print(n, 'cards; claims', dict(claims))
for k, v in sorted(bad.items()):
    by = defaultdict(list)
    for c, x in v: by[c].append(x[0])
    print(f'\n== {k[0]}, card on {"my" if k[1]=="mine" else "their"} side: {len(by)} cards')
    for c, x in list(by.items())[:int(sys.argv[3]) if len(sys.argv) > 3 else 25]:
        f = cd.get(c.split(' // ')[0].lower(), {})
        print(' ', c, f"{(f.get('power') or {}).get('value','')}/{(f.get('toughness') or {}).get('value','')}", 'at life', x[:6], '|', re.sub(r'\([^)]*\)', '', f.get('oracle_text') or '').replace('\n', ' / ')[:210])
