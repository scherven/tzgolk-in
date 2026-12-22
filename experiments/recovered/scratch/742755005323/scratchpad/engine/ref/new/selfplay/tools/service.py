#!/usr/bin/env python3
"""Run a long job under launchd, so it outlives terminals and Claude sessions.

    service.py start NAME --log FILE -- COMMAND [ARGS...]
    service.py stop NAME [--now]     graceful: SIGTERM (finish the iteration), then unload
    service.py status [NAME]
    service.py remove NAME           unload and delete the plist (after a run is over)

The job runs as `caffeinate -ims COMMAND ...` (keeps the Mac awake; it exits
with the command). Its LaunchAgent is ~/Library/LaunchAgents/com.selfplay.NAME.plist:
- not started at login;
- restarted only after a crash (a non-zero exit), 30 s apart;
- stdout/stderr go to --log.

Don't `kill` the job: launchd restarts anything that exits non-zero. Use
`stop`.
"""

from __future__ import annotations

import os
import plistlib
import signal
import subprocess
import sys
import time
from pathlib import Path

AGENTS = Path.home() / "Library" / "LaunchAgents"
DOMAIN = f"gui/{os.getuid()}"


def label(name: str) -> str:
    return f"com.selfplay.{name}"


def plist_path(name: str) -> Path:
    return AGENTS / f"{label(name)}.plist"


def launchctl(*args, check=False):
    return subprocess.run(["launchctl", *args], capture_output=True, text=True, check=check)


def loaded(name: str) -> bool:
    return launchctl("print", f"{DOMAIN}/{label(name)}").returncode == 0


def pid_of(name: str) -> int | None:
    r = launchctl("print", f"{DOMAIN}/{label(name)}")
    for line in r.stdout.splitlines():
        line = line.strip()
        if line.startswith("pid = "):
            return int(line.split("=")[1])
    return None


def descendants(pid: int) -> list[int]:
    out, todo = [], [pid]
    while todo:
        kids = subprocess.run(["pgrep", "-P", str(todo.pop())], capture_output=True, text=True).stdout.split()
        out += [int(k) for k in kids]
        todo += [int(k) for k in kids]
    return out


def start(name: str, log: str, cmd: list[str]):
    if loaded(name):
        sys.exit(f"{label(name)} is already loaded; `service.py stop {name}` first")
    log_p = Path(log).resolve()
    log_p.parent.mkdir(parents=True, exist_ok=True)
    pl = {
        "Label": label(name),
        "ProgramArguments": ["/usr/bin/caffeinate", "-ims", *cmd],
        "WorkingDirectory": os.getcwd(),
        "EnvironmentVariables": {
            "PATH": "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin",
            "VECLIB_MAXIMUM_THREADS": "1",
            "PYTHONUNBUFFERED": "1",
        },
        "RunAtLoad": True,
        "KeepAlive": {"SuccessfulExit": False},
        "ThrottleInterval": 30,
        "StandardOutPath": str(log_p),
        "StandardErrorPath": str(log_p),
        "ProcessType": "Standard",
    }
    AGENTS.mkdir(exist_ok=True)
    with open(plist_path(name), "wb") as f:
        plistlib.dump(pl, f)
    r = launchctl("bootstrap", DOMAIN, str(plist_path(name)))
    if r.returncode != 0:
        sys.exit(f"launchctl bootstrap failed: {r.stderr.strip()}")
    print(f"started {label(name)}; log: {log_p}")
    print(f"stop with: {sys.argv[0]} stop {name}")


def stop(name: str, now: bool):
    if not loaded(name):
        print(f"{label(name)} is not loaded")
        return
    pid = pid_of(name)
    if pid and not now:
        # SIGTERM every process under caffeinate: trainers finish their
        # iteration and save; wrapper scripts and collectors just exit.
        for k in descendants(pid):
            try:
                os.kill(k, signal.SIGTERM)
            except ProcessLookupError:
                pass
        print("asked the job to stop after its current iteration; waiting...")
        for _ in range(3600):
            if pid_of(name) is None:
                break
            time.sleep(1)
    launchctl("bootout", f"{DOMAIN}/{label(name)}")
    print(f"unloaded {label(name)} (plist kept: {plist_path(name)})")


def status(name: str | None):
    names = [name] if name else sorted(p.stem.removeprefix("com.selfplay.") for p in AGENTS.glob("com.selfplay.*.plist"))
    for n in names:
        st = "running" if pid_of(n) else ("loaded, not running" if loaded(n) else "not loaded")
        print(f"{label(n)}: {st}")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    cmd, rest = sys.argv[1], sys.argv[2:]
    if cmd == "start":
        if "--" not in rest or len(rest) < 4:
            sys.exit(__doc__)
        i = rest.index("--")
        opts, job = rest[:i], rest[i + 1:]
        name = opts[0]
        log = opts[opts.index("--log") + 1] if "--log" in opts else f"{name}.log"
        start(name, log, job)
    elif cmd == "stop":
        stop(rest[0], "--now" in rest)
    elif cmd == "status":
        status(rest[0] if rest else None)
    elif cmd == "remove":
        stop(rest[0], now=False)
        plist_path(rest[0]).unlink(missing_ok=True)
        print("removed")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
