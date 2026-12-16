#!/usr/bin/env python3
"""Reload stopped launchd services at a set time (their plists are kept by `service.py stop`).

    service.py start resume --log LOG -- /usr/local/bin/python3.12 selfplay/tools/resume_at.py 23:00 NAME [NAME...]

Waits until the next HH:MM, then `launchctl bootstrap`s each NAME's plist that
isn't loaded. Ctrl-C / SIGTERM before then cancels it; nothing is lost.
"""
import datetime, signal, subprocess, sys, time
sys.path.insert(0, str(__import__("pathlib").Path(__file__).parent))
from service import DOMAIN, loaded, plist_path


def say(m):
    print(f"{time.strftime('%F %T')}  {m}", flush=True)


signal.signal(signal.SIGTERM, lambda *_: (say("cancelled"), sys.exit(0)))
signal.signal(signal.SIGINT, lambda *_: (say("cancelled"), sys.exit(0)))
hh, mm = map(int, sys.argv[1].split(":"))
names = sys.argv[2:]
now = datetime.datetime.now()
at = now.replace(hour=hh, minute=mm, second=0, microsecond=0)
if at <= now:
    at += datetime.timedelta(days=1)
say(f"will reload {', '.join(names)} at {at:%F %H:%M}")
while datetime.datetime.now() < at:
    time.sleep(min(30, max(1, (at - datetime.datetime.now()).total_seconds())))
for n in names:
    if loaded(n):
        say(f"{n} is already loaded")
        continue
    r = subprocess.run(["launchctl", "bootstrap", DOMAIN, str(plist_path(n))], capture_output=True, text=True)
    say(f"reloaded {n}" if r.returncode == 0 else f"{n} failed: {r.stderr.strip()}")
say("finished")
