#!/usr/bin/env python3
"""Run a command on this Mac inside a shared limit of threads.

usage: python3 mtg/tools/slots.py N COMMAND ARGS...     # N threads, 1 to 3
       python3 mtg/tools/slots.py status                # who holds what

The user, 2026-12-22: use only half of the Mac (7 of 14 cores) for all our jobs together. Every build, test and
program of an agent goes through here. It waits until N of the 7 slots are free, then becomes the command, with
low priority (nice 15). The slots belong to the command and its children and are free again when all have ended,
however they end.

It tells cargo, the test runner and rayon to use N threads. A program with a thread argument of its own must be
given N there; `cargo -j` above N is refused.
"""
import fcntl
import os
import random
import re
import sys
import time

SLOTS = int(os.environ.get("MTG_SLOTS", "7"))
MOST = 3
DIR = os.environ.get("MTG_SLOTS_DIR", os.path.expanduser("~/.mtg-slots"))


def take(n: int):
    """n locked files, or none: never holds some while it waits for others."""
    got = []
    for i in range(SLOTS):
        fd = os.open(os.path.join(DIR, f"slot{i}"), os.O_RDWR | os.O_CREAT, 0o644)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            os.close(fd)
            continue
        got.append(fd)
        if len(got) == n:
            return got
    for fd in got:
        os.close(fd)
    return None


def status():
    busy = 0
    for i in range(SLOTS):
        fd = os.open(os.path.join(DIR, f"slot{i}"), os.O_RDWR | os.O_CREAT, 0o644)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            print(f"slot {i}: free")
        except BlockingIOError:
            busy += 1
            print(f"slot {i}: {os.read(fd, 300).decode(errors='replace').strip()}")
        os.close(fd)
    print(f"{busy} of {SLOTS} in use")


def main():
    os.makedirs(DIR, exist_ok=True)
    if sys.argv[1:] == ["status"]:
        return status()
    if len(sys.argv) < 3 or not sys.argv[1].isdigit() or not 1 <= int(sys.argv[1]) <= MOST:
        sys.exit(f"usage: slots.py N COMMAND ARGS...   (N from 1 to {MOST})   or: slots.py status")
    n, cmd = int(sys.argv[1]), sys.argv[2:]
    if os.path.basename(cmd[0]) == "cargo":
        own = cmd[: cmd.index("--")] if "--" in cmd else cmd
        jobs = re.search(r"(?:^| )(?:-j|--jobs)[ =]?(\d+)", " ".join(own))
        if jobs and int(jobs.group(1)) > n:
            sys.exit(f"slots.py: cargo is told {jobs.group(1)} jobs but {n} slots were asked for. Leave -j out.")
    if os.environ.get("MTG_SLOTS_HELD"):
        os.execvp(cmd[0], cmd)  # inside a command that has its slots already
    began = told = time.time()
    while not (got := take(n)):
        if time.time() - told > 60:
            told = time.time()
            print(f"slots.py: waiting {told - began:.0f} s for {n} of {SLOTS} slots", file=sys.stderr, flush=True)
        time.sleep(0.5 + random.random())
    for fd in got:
        os.ftruncate(fd, 0)
        os.pwrite(fd, f"pid {os.getpid()} since {time.strftime('%H:%M:%S')}: {' '.join(cmd)[:200]}\n".encode(), 0)
        os.set_inheritable(fd, True)
    os.environ.update(MTG_SLOTS_HELD=str(n), CARGO_BUILD_JOBS=str(n), RUST_TEST_THREADS=str(n), RAYON_NUM_THREADS=str(n))
    os.nice(max(0, 15 - os.nice(0)))
    try:
        os.execvp(cmd[0], cmd)
    except OSError as e:
        sys.exit(f"slots.py: {cmd[0]}: {e}")


main()
