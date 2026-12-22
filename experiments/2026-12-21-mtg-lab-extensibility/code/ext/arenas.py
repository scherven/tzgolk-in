# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/arenas.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Runs a list of arenas one after another; each result is kept, so a rerun goes on.
usage: python3.12 arenas.py LIST.json THREADS     LIST: [{"name","format","decks","a","b","deals","seed"}]
Writes OUT/NAME.json (arena's summary line + "secs") and OUT/NAME.games.jsonl (one line per game)."""
import json, os, signal, subprocess, sys, time
E = '/private/tmp/claude-501/s/742755005323/scratchpad/ext/'
OUT = E + 'arena/'
BIN = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/heur-lab/bin/mtg-play7'
os.makedirs(OUT, exist_ok=True)
child = None
def stop(*_):
    if child: child.kill()
    sys.exit(130)
signal.signal(signal.SIGTERM, stop); signal.signal(signal.SIGINT, stop)
for s in json.load(open(sys.argv[1])):
    f = OUT + s['name'] + '.json'
    if os.path.exists(f):
        continue
    g = OUT + s['name'] + '.games.jsonl'
    env = {**os.environ, 'MTG_FORMAT': s['format'], 'MTG_HUMAN_DECKS': s['decks'], **s.get('env', {})}
    cmd = [s.get('bin', BIN), 'arena', '--a', s['a'], '--b', s['b'], '--deals', str(s['deals']), '--players', '2',
           '--threads', sys.argv[2], '--seed', str(s.get('seed', 11)), '--quiet', '--results', g + '.tmp', *s.get('extra', [])]
    t = time.time()
    child = subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    out, err = child.communicate()
    if child.returncode:
        print(s['name'], 'FAILED', err[-500:], flush=True); continue
    r = json.loads(out.strip().splitlines()[-1]); r['secs'] = round(time.time() - t, 1); r['spec'] = s
    os.replace(g + '.tmp', g)
    open(f + '.tmp', 'w').write(json.dumps(r)); os.replace(f + '.tmp', f)
    print(f"{s['name']:28s} win {r['win']:.3f} +-{r['win_ci95']:.3f}  games {r['games']}  {r['games']/r['secs']:.1f}/s", flush=True)
