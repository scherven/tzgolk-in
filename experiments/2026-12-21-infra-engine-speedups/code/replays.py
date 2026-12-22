#!/usr/bin/env python3.12
"""Replay many logged games with one build, several processes at a time, and report every game that doesn't replay.
usage: replays.py BIN OUT.jsonl THREADS LOG...      (environment is passed on; logs already in OUT are skipped)
Each line of OUT: log, rc, games, mismatches, first message, user seconds, instructions. Ctrl-C keeps what is done."""
import json, os, re, signal, subprocess, sys, time
binary, out, n, logs = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4:]
done = {json.loads(l)["log"]: json.loads(l) for l in open(out)} if os.path.exists(out) else {}
todo = [l for l in logs if l not in done]
running = {}
def stop(*_):
    for p, _ in running.values():
        p.terminate()
    sys.exit(130)
signal.signal(signal.SIGINT, stop)
signal.signal(signal.SIGTERM, stop)
tmp = out + ".tmp"
os.makedirs(tmp, exist_ok=True)
while todo or running:
    while todo and len(running) < n:
        l = todo.pop(0)
        f = open(f"{tmp}/{len(done) + len(running)}-{os.getpid()}-{len(todo)}", "w+")
        running[l] = (subprocess.Popen(["/usr/bin/time", "-l", binary, "replay-check", "--log", l], stdout=f, stderr=subprocess.STDOUT), f)
    for l, (p, f) in list(running.items()):
        if p.poll() is None:
            continue
        f.flush(); f.seek(0)
        t = f.read()
        f.close(); os.remove(f.name)
        m = re.search(r"(\d+) games replayed, (\d+) mismatch", t) or re.search(r"(\d+) games", t)
        bad = [x for x in t.splitlines() if "game " in x or "panicked" in x or "AUDIT" in x or "error" in x.lower()][:4]
        r = dict(log=l, rc=p.returncode, games=int(m[1]) if m else 0, bad=int(m[2]) if m and m.lastindex > 1 else -1, note=" | ".join(bad)[:400],
                 user=float((re.search(r"([\d.]+) user", t) or [0, 0])[1]), ins=float((re.search(r"(\d+)\s+instructions", t) or [0, 0])[1]))
        done[l] = r
        open(out, "a").write(json.dumps(r) + "\n")
        print(f"{os.path.relpath(l, os.path.dirname(os.path.dirname(l)))}: rc {r['rc']} games {r['games']} mismatches {r['bad']} {r['note'][:200]}", flush=True)
        del running[l]
    time.sleep(0.2)
rs = [done[l] for l in logs]
print(f"{len(rs)} logs, {sum(r['games'] for r in rs)} games, {sum(max(r['bad'], 0) for r in rs)} mismatches, {sum(r['rc'] != 0 for r in rs)} runs with an error code; {sum(r['ins'] for r in rs) / 1e9:.1f}G instructions")
