# Copied verbatim from the session scratchpad (experiments/recovered/scratch/619014157578/scratchpad/walk/show_game.py), written 2026-12-18 23:20 local; never committed.
import json, sys
d = json.loads(open(sys.argv[1]).readline()); seat = int(sys.argv[2]); which = int(sys.argv[3])
games = [g for m in d['matches'] for g in m['games'] if seat in g['seats']]
g = games[which]; me = g['seats'].index(seat)
print('seats', g['seats'], 'me=player', me, 'first', g['first'], 'winner', g['winner'], 'turns', g['turns'])
print('MY DECK lands/spells:', sorted(d['decks'][seat]))
last = None
for x in g['decisions']:
    t = x['t']; opts = t.get('options', [])
    ch = opts[x['c']] if x['c'] < len(opts) else '?'
    if ch in ('PassPriority',) and x['p'] != me: continue
    if x['n'] <= 1: continue
    if any(ch.startswith(s) for s in ('TapLand', 'ActivateMana', 'SpendPool')): continue
    key = (t['turn'], t['phase'])
    if key != last:
        bf = t['battlefield']
        side = lambda p: ', '.join(f"{o['name']}{'(T)' if o['tapped'] else ''}" for o in bf if o['controller'] == p and 'Land' not in o['types'])
        lands = lambda p: sum(1 for o in bf if o['controller'] == p and 'Land' in o['types'])
        P = t['players']
        print(f"\n== T{t['turn']} {t['phase']} active=p{t['active']}  life me {P[me]['life']} opp {P[1-me]['life']} | my lands {lands(me)} hand {P[me]['hand']}\n   my board: {side(me)}\n   opp board: {side(1-me)} (lands {lands(1-me)}, hand {len(P[1-me]['hand'])})")
        last = key
    who = 'ME ' if x['p'] == me else 'opp'
    if x['p'] == me:
        ranked = sorted(range(len(opts)), key=lambda i: -x['w'][i])[:4]
        alts = '; '.join(f"{opts[i][:60]} {x['w'][i]:.2f}" for i in ranked if i != x['c'])
        print(f"  {who} -> {ch[:90]}  ({x['w'][x['c']]:.2f})   alts: {alts}")
    else:
        print(f"  {who} -> {ch[:90]}")
P = g['last']['players']; print('\nEND life me', P[me]['life'], 'opp', P[1-me]['life'])
