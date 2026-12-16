#!/usr/bin/env python3
"""Run `ladder.py step` generation after generation, unattended (TRAINING.md §1).

    tools/train_forever.py --run core4                 # until stopped
    tools/train_forever.py --run core4 --max-gens 40 --max-hours 48
    tools/train_forever.py --run core4 --status        # print status.json

Guarantees:
  * Nothing only in memory: every game, training checkpoint and net is on disk
    before the loop counts it (ladder.py and its children do that), and this
    loop's own state (status.json) is written atomically after every event.
    Kill it at any moment and starting it again resumes.
  * Ctrl-C / SIGTERM once: the running stage saves and stops, then this exits.
    Twice: the child is killed (finished games/checkpoints are still kept).
    Creating data/runs/NAME/STOP has the same effect as one Ctrl-C, between
    generations (`touch` it from anywhere; it is removed when honoured).
  * A failure is retried with exponential backoff (30 s .. 30 min), since
    every stage resumes rather than restarts.
  * It cannot fill the disk: replay dirs older than the training window (plus
    `--keep-extra`) are deleted (not with run config keep_replay=1), and it
    pauses while free space is below `--min-free-gb`. Below `--alert-free-gb`
    (30) it adds a line to status.json `alerts`; with keep_replay=1, where
    nothing is pruned, it also pauses there.
  * Optional plateau stop: `--patience K` ends the run after K consecutive
    rejected generations.

Watch: data/runs/NAME/status.json (machine-readable), supervisor.log (history),
work/genNNNN/ladder.log (child output), and `ladder.py report --run NAME`.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ladder  # noqa: E402

STOP = {"n": 0, "why": ""}
CHILD: dict = {"p": None}


def now() -> str:
    return time.strftime("%Y-%m-%d %H:%M:%S")


def on_signal(sig, _f):
    STOP["n"] += 1
    STOP["why"] = f"signal {sig}"
    p = CHILD["p"]
    if p is not None and p.poll() is None:
        try:
            p.send_signal(signal.SIGINT if STOP["n"] == 1 else signal.SIGKILL)
        except ProcessLookupError:
            pass


class Sup:
    def __init__(self, a):
        self.a = a
        self.run = ladder.Run(a.run)
        self.status_path = self.run.dir / "status.json"
        self.log_path = self.run.dir / "supervisor.log"
        self.started = time.time()
        self.fails = 0
        self.last_error = ""
        self.built = 0
        self.alerts: list[str] = []
        self.active: set[str] = set()

    def say(self, msg: str):
        print(msg, flush=True)
        with self.log_path.open("a") as f:
            f.write(f"{now()}  {msg}\n")

    def status(self, state: str, extra: dict | None = None):
        rows = self.run.rows()
        doc = {
            "state": state, "updated": now(), "pid": os.getpid(),
            "uptime_h": round((time.time() - self.started) / 3600, 2),
            "run": self.run.name, "generations": len(rows), "best": self.run.best(),
            "building": ladder.gid(self.run.last_gen() + 1),
            "built_this_session": self.built,
            "consecutive_failures": self.fails, "last_error": self.last_error,
            "disk_free_gb": round(shutil.disk_usage(self.run.dir).free / 1e9, 1),
            "alerts": self.alerts[-20:],
            "recent": [{"gen": r["gen"], "accepted": r["accepted"],
                        "win_vs_best": round(r["gate"]["win_share"], 3),
                        "anchor_centred": round(r["anchor"]["centred_score"], 2) if r.get("anchor") else None}
                       for r in rows[-10:]],
        }
        rp = self.run.replay(self.run.last_gen())
        try:
            doc["selfplay_progress"] = json.loads((rp / "progress.json").read_text())
        except (OSError, ValueError):
            pass
        if extra:
            doc.update(extra)
        ladder.atomic_write(self.status_path, json.dumps(doc, indent=2) + "\n")

    def alert(self, key: str, msg: str):
        """One status.json `alerts` line per episode of condition `key`."""
        if key not in self.active:
            self.active.add(key)
            self.alerts.append(f"{now()}  {msg}")
            self.say("ALERT " + msg)

    def prune(self, c: dict):
        """Delete replay dirs no longer inside the training window (never with keep_replay=1)."""
        if c.get("keep_replay"):
            return
        reps = sorted((self.run.dir / "replay").glob("g*"), reverse=True)
        total = 0
        keep = 0
        for d in reps:
            if total >= c["window"]:
                break
            try:
                total += int(json.loads((d / "progress.json").read_text())["records"])
            except (OSError, ValueError, KeyError):
                pass
            keep += 1
        for d in reps[keep + self.a.keep_extra:]:
            self.say(f"prune: deleting {d} (outside the {c['window']}-record window)")
            shutil.rmtree(d, ignore_errors=True)

    def plateaued(self) -> bool:
        k = self.a.patience
        rows = self.run.rows()
        return k > 0 and len(rows) >= k and not any(r["accepted"] for r in rows[-k:])

    def loop(self) -> int:
        self.say(f"supervisor: run {self.run.name} starting (pid {os.getpid()}), {len(self.run.rows())} generations so far")
        stopfile = self.run.dir / "STOP"
        while True:
            if STOP["n"]:
                break
            if stopfile.exists():
                stopfile.unlink()
                STOP["why"] = "STOP file"
                break
            if self.a.max_gens and self.run.last_gen() >= self.a.max_gens:
                STOP["why"] = f"reached {self.a.max_gens} generations"
                break
            if self.a.max_hours and time.time() - self.started > self.a.max_hours * 3600:
                STOP["why"] = f"reached {self.a.max_hours} h"
                break
            if self.plateaued():
                STOP["why"] = f"{self.a.patience} consecutive generations rejected (plateau)"
                break
            c = self.run.cfg()   # re-read: `config --set keep_replay=1` applies to the next generation
            free = shutil.disk_usage(self.run.dir).free / 1e9
            if free < self.a.alert_free_gb:
                self.alert("disk", f"disk: {free:.1f} GB free < {self.a.alert_free_gb:g} GB"
                           + (" with keep_replay=1 (nothing is pruned); paused" if c.get("keep_replay") else ""))
                if c.get("keep_replay"):
                    self.status("paused-disk-alert")
                    self.sleep(600)
                    continue
            else:
                self.active.discard("disk")
            if free < self.a.min_free_gb:
                self.status("paused-disk")
                self.say(f"disk: {free:.1f} GB free < {self.a.min_free_gb}; waiting")
                self.sleep(600)
                continue
            self.prune(c)
            self.status("running")
            g = self.run.last_gen() + 1
            self.say(f"gen {ladder.gid(g)}: starting")
            cmd = [sys.executable, str(Path(__file__).resolve().parent / "ladder.py"), "step", "--run", self.run.name]
            p = subprocess.Popen(cmd, start_new_session=True)
            CHILD["p"] = p
            while p.poll() is None:
                try:
                    p.wait(timeout=60)
                except subprocess.TimeoutExpired:
                    self.status("running")
            CHILD["p"] = None
            rc = p.returncode
            if rc == 0:
                self.fails = 0
                self.built += 1
                r = self.run.rows()[-1] if self.run.rows() else {}
                self.say(f"gen {ladder.gid(g)}: done, {'accepted' if r.get('accepted') else 'rejected'}; "
                         f"win vs {r.get('best_before')} {r.get('gate', {}).get('win_share', float('nan')):.3f}")
                continue
            if STOP["n"]:
                break
            self.fails += 1
            self.last_error = f"ladder step exited {rc} at {now()}"
            delay = min(30 * 2 ** (self.fails - 1), 1800)
            self.say(f"gen {ladder.gid(g)}: failed (exit {rc}); retry {self.fails} in {delay}s")
            self.status("backoff")
            self.sleep(delay)
        self.say(f"supervisor: stopped ({STOP['why']})")
        self.status("stopped", {"stop_reason": STOP["why"]})
        return 0

    def sleep(self, s: float):
        end = time.time() + s
        while time.time() < end and not STOP["n"] and not (self.run.dir / "STOP").exists():
            time.sleep(1)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--run", default="core4")
    ap.add_argument("--max-gens", type=int, default=0)
    ap.add_argument("--max-hours", type=float, default=0)
    ap.add_argument("--patience", type=int, default=0)
    ap.add_argument("--keep-extra", type=int, default=1)
    ap.add_argument("--min-free-gb", type=float, default=4)
    ap.add_argument("--alert-free-gb", type=float, default=30,
                    help="below this: an alert in status.json; with keep_replay=1 also a pause")
    ap.add_argument("--status", action="store_true")
    a = ap.parse_args()
    ladder.ensure_data_dir()
    run = ladder.Run(a.run)
    if a.status:
        p = run.dir / "status.json"
        print(p.read_text() if p.exists() else "no status yet")
        return 0
    run.cfg()  # exits if the run does not exist
    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)
    return Sup(a).loop()


if __name__ == "__main__":
    sys.exit(main())
