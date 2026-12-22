import json, sys
for f in sys.argv[1:]:
    e = json.loads(open(f).readline()); g = e['matches'][0]['games'][0]; d = g['decisions']; n = len(d); key = lambda x: (x['p'], json.dumps(x['c']), x['n'])
    i = n - 2
    while i >= 2 and [key(x) for x in d[i-2:i]] == [key(x) for x in d[-2:]]: i -= 2
    print('==', f[-12:], g['end'], 'turn', g['turns'], 'seat', d[i]['p'], 'seats', g['seats'], 'loop from', i, 'of', n)
    for x in d[i-1:i+4]:
        print('  ', {k: v for k, v in x.items() if k != 't'}, json.dumps(x['t'])[:1100])
