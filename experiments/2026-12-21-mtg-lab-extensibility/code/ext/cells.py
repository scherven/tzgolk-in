# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/cells.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Room cells for the drafter test. usage: python3.12 cells.py LIST.json THREADS   LIST: [{"name","format","a","b","na","rooms","seed"}]
Seats: na copies of agent a, the rest b. Counts games between an a seat and a b seat. Interval clusters by room.
Rooms are appended by the room binary and counted, so a rerun goes on; a finished cell has NAME.json."""
import collections, json, os, signal, subprocess, sys, time
import numpy as np
E = '/private/tmp/claude-501/s/742755005323/scratchpad/ext/'; OUT = E + 'cells/'; os.makedirs(OUT, exist_ok=True)
REPO = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/'
child = None
def stop(*_):
    if child: child.terminate()
    sys.exit(130)
signal.signal(signal.SIGTERM, stop); signal.signal(signal.SIGINT, stop)
def score(f, a, b):
    rooms, ends = [], collections.Counter()
    for l in open(f):
        try: r = json.loads(l)
        except ValueError: continue
        w = n = 0
        for m in r['matches']:
            for g in m['games']:
                ends[g['end']['kind']] += 1
                s = g['seats']; ag = [r['agents'][x] for x in s]
                if set(ag) != {a, b}: continue
                me = s[ag.index(a)]
                n += 1; w += 0.5 if g['winner'] is None else float(g['winner'] == me)
        rooms.append((w, n))
    x = np.array(rooms, float); p = x[:, 0].sum() / x[:, 1].sum()
    se = np.sqrt(((x[:, 0] - p * x[:, 1]) ** 2).sum()) / x[:, 1].sum()
    return dict(win=round(p, 4), ci95=round(1.96 * se, 4), games=int(x[:, 1].sum()), rooms=len(x), ends=dict(ends))
for s in json.load(open(sys.argv[1])):
    f, o = OUT + s['name'] + '.jsonl', OUT + s['name'] + '.json'
    if os.path.exists(o): continue
    agents = f"{s['a']}*{s['na']},{s['b']}*{8 - s['na']}"
    env = {**os.environ, 'MTG_FORMAT': s['format']}; t = time.time()
    child = subprocess.Popen([REPO + 'mtg/data.nosync/heur-lab/bin/mtg8', 'run', '--format', s['format'], '--agents', agents, '--rooms', str(s['rooms']),
                              '--seed', str(s['seed']), '--threads', sys.argv[2], '--out', f], env=env, cwd=REPO, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    out, _ = child.communicate()
    if child.returncode:
        print(s['name'], 'FAILED', out[-600:], flush=True); continue
    r = {**score(f, s['a'], s['b']), 'secs': round(time.time() - t), 'spec': s}
    open(o + '.tmp', 'w').write(json.dumps(r)); os.replace(o + '.tmp', o)
    print(f"{s['name']:22s} win {r['win']:.3f} +-{r['ci95']:.3f}  cross games {r['games']} rooms {r['rooms']} {r['ends']} {r['secs']} s", flush=True)
