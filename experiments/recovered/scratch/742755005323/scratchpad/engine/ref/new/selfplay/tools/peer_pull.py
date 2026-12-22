#!/usr/bin/env python3
"""Keep a local copy of a file from another computer's run directory, as a
trainctl job (or once, without --job).

usage: python selfplay/tools/peer_pull.py PEER RUN PATH DEST [--every-min 20] [--job RUN_DIR]

PEER is a name from ~/.trainctl.json "peers", RUN one of its runs and PATH a
file in that run's directory (as /api/manifest lists it). PATH may end in a
glob such as nets/*.safetensors: the newest matching file (by name) is taken.
DEST is replaced atomically, and only when the peer's copy changed (size or
mtime), so a reader never sees half a file. An unreachable peer is logged
and retried at the next pass; the old DEST stays.

Also importable: pull(peer, run, path, dest) -> True if DEST changed.

--job RUN_DIR: writes RUN_DIR/ppo.pid, status.json and log.jsonl (one row
per change), and stops at RUN_DIR/STOP. trainctl job config: {"kind": "job",
"cmd": ["{py}", "selfplay/tools/peer_pull.py", PEER, RUN, PATH, DEST,
"--job", "{run}"]}.
"""
from __future__ import annotations

import argparse
import fnmatch
import json
import os
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/train"))
from model import replace_file  # noqa: E402  (os.replace, retried while Windows has the file open)

CFG = Path.home() / ".trainctl.json"


def _get(peer: str, route: str, args: dict, timeout: float = 600):
    cfg = json.loads(CFG.read_text())
    url = cfg["peers"][peer].rstrip("/")
    req = urllib.request.Request(f"{url}/api/{route}?{urllib.parse.urlencode(args)}", headers={"X-Token": cfg["token"]})
    return urllib.request.urlopen(req, timeout=timeout)


def resolve(peer: str, run: str, path: str) -> tuple[str, list] | None:
    """(the file's path in the run, [size, mtime]); for a glob, the newest match by name."""
    with _get(peer, "manifest", {"run": run}, 60) as r:
        files = json.loads(r.read())["files"]
    hits = sorted(k for k in files if fnmatch.fnmatch(k, path))
    return (hits[-1], files[hits[-1]]) if hits else None


def pull(peer: str, run: str, path: str, dest: str | Path) -> bool:
    dest = Path(dest)
    hit = resolve(peer, run, path)
    if not hit:
        return False
    rel, sig = hit
    stamp = dest.with_name(dest.name + ".src")
    if dest.exists() and stamp.exists() and json.loads(stamp.read_text()) == {"path": rel, "sig": sig}:
        return False
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".part")
    with _get(peer, "file", {"run": run, "path": rel}) as r, open(tmp, "wb") as f:
        while chunk := r.read(1 << 20):
            f.write(chunk)
    if tmp.stat().st_size != sig[0]:
        tmp.unlink()
        raise IOError(f"{peer}:{run}/{rel}: got {tmp.stat().st_size if tmp.exists() else 0} bytes, expected {sig[0]}")
    replace_file(tmp, dest)
    stamp.write_text(json.dumps({"path": rel, "sig": sig}))
    return True


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("peer"); ap.add_argument("run"); ap.add_argument("path"); ap.add_argument("dest")
    ap.add_argument("--every-min", type=float, default=20)
    ap.add_argument("--job", default=None)
    a = ap.parse_args()
    dest = Path(a.dest) if Path(a.dest).is_absolute() else REPO / a.dest
    if not a.job:
        print("updated" if pull(a.peer, a.run, a.path, dest) else "unchanged")
        return
    job = Path(a.job)
    (job / "ppo.pid").write_text(str(os.getpid()))
    passes = changes = 0
    t0 = time.time()
    while True:
        note = ""
        try:
            if pull(a.peer, a.run, a.path, dest):
                changes += 1
                with open(job / "log.jsonl", "a") as f:
                    f.write(json.dumps({"iter": changes, "t": time.strftime("%F %T"), "bytes": dest.stat().st_size,
                                        "collect_s": 0, "update_s": 0}) + "\n")
        except Exception as e:  # the peer may be asleep or restarting: try again next pass
            note = f"pull failed: {e}"[:200]
            print(note, flush=True)
        passes += 1
        st = {"run": job.name, "iter": changes, "iters": None, "elapsed_s": time.time() - t0,
              "sec_per_iter": a.every_min * 60, "updated": time.strftime("%F %T"), "note": note or f"{passes} passes"}
        tmp = job / "status.json.tmp"; tmp.write_text(json.dumps(st)); replace_file(tmp, job / "status.json")
        for _ in range(int(a.every_min * 60 / 2)):
            if (job / "STOP").exists():
                return
            time.sleep(2)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
