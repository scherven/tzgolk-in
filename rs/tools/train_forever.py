#!/usr/bin/env python3
"""train_forever.py -- a leave-it-for-a-week supervisor around tools/ladder.py.

`ladder.py` advances the self-play -> train -> export -> race loop by exactly
one generation and is already fully idempotent, resumable, and self-quarantining
(a half-built net never becomes "newest"). This program does the one thing it
does not: run it over and over, unattended, for days, surviving crashes and
corruption, and stopping on its own when the net stops getting better.

    tools/train_forever.py                 # run until it plateaus (or you stop it)
    tools/train_forever.py --status        # print the live status JSON and exit
    tools/train_forever.py --max-days 8    # also stop after a wall-clock budget

WHAT IT GUARANTEES

  * Progress is never only in memory. Every unit of expensive work (each
    self-play game, each trained net) is flushed to disk by the child before
    this loop learns of it, and the loop's own state is written atomically after
    every event. Kill it at any instant -- Ctrl-C, `kill`, power loss -- and the
    next start resumes from what is on disk. See `_atomic_write`, `run_forever`.

  * A bad file is detected and rolled back, not trusted. A generation is only
    ever built on the newest net that is a *real* safetensors container
    (`_newest_gen`), and any published net that has gone bad is moved out of the
    way so the loop falls back to the last good one (`_quarantine_corrupt_nets`).
    A replay directory that has been truncated or lost (the iCloud-eviction
    failure that cost a 15 h run) is detected and regenerated (`_replay_ok`,
    `_quarantine_replay`).

  * A failure is retried, not fatal. Any non-zero generation is retried with
    exponential backoff (`_sleep`), because ladder.py resumes rather than
    restarts; the loop keeps going until it succeeds or you stop it.

  * It stops when it stops paying. Two consecutive freshly-built generations
    that fail to clearly beat their predecessor (95% CI above zero, at full
    blocks) end the run as "converged" -- ladder.py's own stopping rule
    (`_plateau_reason`).

  * It cannot fill the disk. Old replay directories are pruned to the most
    recent few (`_prune_replays`), and the loop pauses rather than crashes if
    free space falls under a floor (`_ensure_disk`).

Everything worth watching is in data/loop/status.json (machine-readable, what a
remote assistant reads to answer "how is it going") and data/loop/supervisor.log
(human-readable history). Per-generation child output is in data/loop/gen-*.log.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import select
import shutil
import signal
import sys
import time
from collections import deque
from datetime import datetime, timezone
from pathlib import Path

# Reuse ladder.py's disk-truth helpers verbatim rather than letting a second
# copy drift: the shard format, the container check and the stopping rule must
# mean exactly the same thing here as they do there.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import ladder  # noqa: E402

REPO = ladder.REPO
DATA = REPO / "data"
LOOP = DATA / "loop"
STATUS = LOOP / "status.json"
STATE = LOOP / "state.json"
LOG = LOOP / "supervisor.log"
QUARANTINE = LOOP / "quarantine"

# Matches both ladder naming schemes: replay-gen0025 (small) and replay-genm0001
# (main). Generation ids themselves are parsed with ladder.parse_gen.
REPLAY_RE = re.compile(r"replay-genm?\d+$")


def _now() -> str:
    return datetime.now(timezone.utc).astimezone().isoformat(timespec="seconds")


def _atomic_write(path: Path, text: str) -> None:
    """Write via a sibling temp file and os.replace, so a reader (or a crash
    mid-write) never sees a half-written status/state file."""
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + f".tmp{os.getpid()}")
    with tmp.open("w") as f:
        f.write(text)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, path)


def _disk_free_gb(path: Path = REPO) -> float:
    try:
        return shutil.disk_usage(path).free / 1e9
    except OSError:
        return float("nan")


def _newest_id(size: str | None = None) -> str | None:
    """The newest gen id that is a real safetensors container, of architecture
    `size` (small/main) or of any architecture when size is None.

    This is the recovery anchor: a corrupt or truncated net is simply not
    counted, so the loop transparently builds on the last good generation. It
    returns None instead of exiting when there is nothing.
    """
    best = None   # (num, id)
    for p in ladder.CKPT.glob("gen*.safetensors"):
        pg = ladder.parse_gen(p.stem)
        if pg is None or not ladder.is_real_safetensors(p):
            continue
        s, n = pg
        if (size is None or s == size) and (best is None or n > best[0]):
            best = (n, p.stem)
    return best[1] if best else None


def _replay_ok(replay: Path) -> bool:
    """Cheap integrity check for a self-play directory.

    Distinguishes "the games are there" from "the directory was evicted /
    truncated out from under selfplay" -- schema written, manifest parses to a
    positive game count, at least one shard present and larger than its header.
    """
    if not replay.is_dir():
        return False
    if not (replay / "schema.json").exists():
        return False
    if ladder.games_in(replay) <= 0:
        return False
    shards = list(replay.glob("*.tzr"))
    if not shards:
        return False
    return any(s.stat().st_size > 64 for s in shards)


class Supervisor:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.stop = False
        self.stop_reason: str | None = None
        self.proc: object | None = None  # the live ladder child, for signals
        # Live, in-memory view mirrored to status.json.
        self.stage = "starting"
        self.progress = ""
        self.building: str | None = None
        self.recent: deque[str] = deque(maxlen=30)
        # Persisted run state; resumed if a state file is already on disk so a
        # supervisor restart continues the same campaign.
        self.state = {
            "run_started": _now(),
            "gens_built_this_run": [],   # gen numbers built since this campaign began
            "consecutive_failures": 0,
            "last_error": "",
        }
        if STATE.exists() and not args.fresh:
            try:
                self.state.update(json.loads(STATE.read_text()))
            except (json.JSONDecodeError, OSError):
                pass
        signal.signal(signal.SIGINT, self._on_signal)
        signal.signal(signal.SIGTERM, self._on_signal)

    # ---------------------------------------------------------------- signals

    def _on_signal(self, sig, _frame) -> None:
        # First signal: ask nicely and forward to the child, which flushes and
        # exits cleanly (ladder + selfplay both handle SIGINT). Second signal
        # while a child is running: hard-kill it.
        if self.stop and self.proc is not None:
            try:
                self.proc.kill()
            except ProcessLookupError:
                pass
            return
        self.stop = True
        self.stop_reason = "interrupted by signal"
        self._say(f"\n  signal {sig}: stopping after the current step flushes "
                  f"(again to kill)")
        if self.proc is not None:
            try:
                self.proc.send_signal(signal.SIGINT)
            except ProcessLookupError:
                pass

    # -------------------------------------------------------------- logging/io

    def _say(self, msg: str) -> None:
        print(msg, flush=True)
        try:
            with LOG.open("a") as f:
                f.write(f"{_now()}  {msg.strip()}\n")
        except OSError:
            pass

    def _ledger_rows(self) -> dict[str, dict]:
        rows: dict[str, dict] = {}
        for row in ladder.blocks_in(ladder.LEDGER):   # tolerant reader
            if isinstance(row, dict) and "gen" in row:
                rows[row["gen"]] = row                 # last write per gen wins
        return rows

    def _history(self) -> list[dict]:
        rows = self._ledger_rows()
        out = []
        for gen in sorted(rows):
            r = rows[gen]
            item = {"gen": gen, "when": r.get("when")}
            for tag in ("prev", "anchor", "champ", "greedy"):
                c = r.get(tag)
                if c:
                    item[tag] = f"{c['mean']:+.2f}±{c['ci']:.2f}/{c['blocks']}"
            out.append(item)
        return out[-20:]

    def write_status(self, state_name: str, extra: dict | None = None) -> None:
        run_start = self.state.get("run_started")
        try:
            up = (datetime.fromisoformat(_now())
                  - datetime.fromisoformat(run_start)).total_seconds() / 3600
        except (ValueError, TypeError):
            up = 0.0
        # The newest net of this campaign's architecture, or -- before its first
        # generation exists -- the seed it will build on.
        newest = _newest_id(self.args.size) or _newest_id()
        seq = self._plateau_sequence()
        doc = {
            "state": state_name,
            "updated": _now(),
            "pid": os.getpid(),
            "run_started": run_start,
            "uptime_h": round(up, 2),
            "newest_gen": newest,
            "size": self.args.size,
            "building_gen": self.building,
            "current_stage": self.stage,
            "progress": self.progress,
            "generations_built_this_run": len(self.state["gens_built_this_run"]),
            "consecutive_failures": self.state["consecutive_failures"],
            "last_error": self.state["last_error"],
            "disk_free_gb": round(_disk_free_gb(), 1),
            "plateau": {
                "improving": not (len(seq) >= 2 and not seq[-1][1] and not seq[-2][1]),
                "recent_vs_prev": [
                    {"gen": g, "improved": imp, "mean": c["mean"], "ci": c["ci"]}
                    for g, imp, c in seq[-4:]
                ],
            },
            "history": self._history(),
            "recent_output": list(self.recent),
        }
        if extra:
            doc.update(extra)
        _atomic_write(STATUS, json.dumps(doc, indent=2))

    def save_state(self) -> None:
        _atomic_write(STATE, json.dumps(self.state, indent=2))

    # ------------------------------------------------------------- self-repair

    def _quarantine_corrupt_nets(self) -> list[str]:
        """Move any published gen net that is no longer a real container aside,
        so `_newest_id` rolls back to the last good one instead of building on
        garbage."""
        moved = []
        for p in ladder.CKPT.glob("gen*.safetensors"):
            if ladder.parse_gen(p.stem) and not ladder.is_real_safetensors(p):
                QUARANTINE.mkdir(parents=True, exist_ok=True)
                dst = QUARANTINE / f"{p.name}.{int(time.time())}"
                try:
                    p.rename(dst)
                    moved.append(p.name)
                except OSError:
                    pass
        if moved:
            self._say(f"  rolled back corrupt net(s): {', '.join(moved)} "
                      f"-> {QUARANTINE}")
        return moved

    def _quarantine_replay(self, replay: Path) -> None:
        QUARANTINE.mkdir(parents=True, exist_ok=True)
        dst = QUARANTINE / f"{replay.name}.bad.{int(time.time())}"
        try:
            replay.rename(dst)
            self._say(f"  replay {replay.name} is corrupt/incomplete -> {dst}; "
                      f"self-play will regenerate it")
        except OSError as e:
            self._say(f"  could not quarantine {replay.name}: {e}")

    def _prune_replays(self, keep: int) -> None:
        """Keep only the most recent `keep` replay-gen* / replay-genm* directories.
        ladder trains each generation on its own generation's self-play, so once
        the next net is published the older replays are dead weight. Ordered by
        mtime so it is scheme-agnostic and never deletes the one in use (which is
        always the newest). Never touches `replay/`, `replay-champ/` or anything
        not matching replay-gen[m]<number>."""
        dirs = []
        for p in DATA.glob("replay-gen*"):
            if p.is_dir() and REPLAY_RE.search(p.name):
                dirs.append((p.stat().st_mtime, p))
        dirs.sort()
        freed = 0
        for _, p in dirs[:-keep] if len(dirs) > keep else []:
            try:
                freed += sum(f.stat().st_size for f in p.rglob("*") if f.is_file())
            except OSError:
                pass
            shutil.rmtree(p, ignore_errors=True)
        if freed:
            self._say(f"  pruned old replay dirs, freed {freed / 1e9:.1f} GB "
                      f"(kept newest {keep})")

    def _ensure_disk(self) -> bool:
        """Return True if there is room to build. Prunes first; if still under the
        floor, the caller waits rather than letting a child fail on a full disk."""
        if _disk_free_gb() >= self.args.min_disk_gb:
            return True
        self._prune_replays(max(1, self.args.keep_replays - 1))
        return _disk_free_gb() >= self.args.min_disk_gb

    # ------------------------------------------------------------- the ladder

    def _child_env(self) -> dict:
        env = os.environ.copy()
        # selfplay warns loudly if this is unset: Accelerate spawns its own pool
        # and fights the batcher threads. Set it for every child.
        env.setdefault("VECLIB_MAXIMUM_THREADS", "1")
        env["PYTHONUNBUFFERED"] = "1"
        return env

    def run_generation(self, building: str) -> int:
        """Run ladder.py once, streaming its output into a per-gen log and the
        live status. Returns ladder's exit code."""
        self.building = building
        child_log = LOOP / f"{building}.log"
        cmd = [
            sys.executable, str(REPO / "tools" / "ladder.py"),
            "--games", str(self.args.games),
            "--steps", str(self.args.steps),
            "--blocks-fast", str(self.args.blocks_fast),
            "--blocks-deep", str(self.args.blocks_deep),
            "--concurrency", str(self.args.concurrency),
            "--selfplay-concurrency", str(self.args.selfplay_concurrency),
            "--size", self.args.size,
        ]
        if self.args.races:
            cmd += ["--races", self.args.races]
        self._say(f"\n=== building {self.building} : {' '.join(cmd[1:])}")
        import subprocess
        self.proc = subprocess.Popen(
            cmd, cwd=REPO, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            bufsize=0, env=self._child_env())
        fd = self.proc.stdout.fileno()
        buf = ""
        forwarded = False
        last_status = 0.0
        logf = child_log.open("a")
        logf.write(f"\n----- {self.building} started {_now()} -----\n")
        try:
            while True:
                if self.stop and not forwarded and self.proc.poll() is None:
                    try:
                        self.proc.send_signal(signal.SIGINT)
                    except ProcessLookupError:
                        pass
                    forwarded = True
                # Wake at least every 2 s even when the child is quiet, to refresh
                # the status file and re-check the stop flag.
                r, _, _ = select.select([fd], [], [], 2.0)
                if r:
                    chunk = os.read(fd, 8192)
                    if not chunk:
                        break
                    buf += chunk.decode("utf-8", "replace")
                    parts = re.split(r"[\r\n]", buf)
                    buf = parts.pop()
                    for raw in parts:
                        line = raw.rstrip()
                        if line:
                            self._absorb_line(line, logf)
                if time.time() - last_status >= 5:
                    self.write_status("running")
                    last_status = time.time()
        finally:
            logf.flush()
            logf.close()
            rc = self.proc.wait()
            self.proc = None
        self._say(f"  {self.building}: ladder exit {rc}")
        return rc

    def _absorb_line(self, line: str, logf) -> None:
        # Which stage are we in? ladder prints a "=== <stage>" banner per step.
        low = line.lower()
        if "=== self-play" in low or "self-play " in low and "games with" in low:
            self.stage = "self-play"
        elif "=== train" in low:
            self.stage = "train"
        elif "=== export" in low:
            self.stage = "export"
        elif "=== race" in low:
            self.stage = "race"
        # Is this a progress counter (games/steps/blocks)? Reuse ladder's patterns.
        for pat, unit, xpat, xname in ladder.PROGRESS:
            m = pat.search(line)
            if m:
                xm = xpat.search(line)
                self.progress = (f"{self.stage}: {m.group(1)}/{m.group(2)} {unit}"
                                 + (f"  {xname} {xm.group(1)}" if xm else ""))
                return   # keep progress spam out of the log tail
        self.recent.append(line)
        try:
            logf.write(line + "\n")
        except OSError:
            pass

    # -------------------------------------------------------------- stopping

    def _plateau_sequence(self) -> list[tuple[str, bool, dict]]:
        """The vs-prev outcome of each generation built in this run that has been
        raced to full blocks, oldest first, each tagged improved/not."""
        rows = self._ledger_rows()
        target = self.args.blocks_fast
        seq = []
        order = sorted(set(self.state["gens_built_this_run"]),
                       key=lambda g: (ladder.parse_gen(g) or ("", 0))[1])
        for gid in order:
            row = rows.get(gid)
            if not row:
                continue
            prev = row.get("prev")
            if not prev or prev.get("blocks", 0) < target:
                continue        # not raced to full blocks yet -- not a verdict
            improved = (prev["mean"] - prev["ci"]) > 0   # CI lower bound above 0
            seq.append((gid, improved, prev))
        return seq

    def _plateau_reason(self) -> str | None:
        if len(self.state["gens_built_this_run"]) < max(2, self.args.min_gens):
            return None
        seq = self._plateau_sequence()
        if len(seq) >= 2 and not seq[-1][1] and not seq[-2][1]:
            return (f"converged: {seq[-2][0]} and {seq[-1][0]} both failed to "
                    f"clearly beat their predecessor at {self.args.blocks_fast} "
                    f"blocks")
        return None

    def _sleep(self, seconds: float, why: str) -> None:
        """Interruptible wait that keeps the status file fresh while it backs off."""
        end = time.time() + seconds
        while time.time() < end and not self.stop:
            self.write_status("backing_off",
                              {"resume_in_s": round(end - time.time()),
                               "why": why})
            time.sleep(min(2.0, end - time.time()))

    # ------------------------------------------------------------------- loop

    def _next_build(self) -> tuple[str, str] | None:
        """(base, building) ids the next generation will use, mirroring
        ladder.newest_gen: warm-start on the newest net of this architecture, or
        -- for the first of a new architecture -- seed from the newest net of any
        architecture and number the new line from one. None if the checkpoint dir
        is empty."""
        size = self.args.size
        same = _newest_id(size)
        if same is not None:
            return same, ladder.gen_id(size, ladder.parse_gen(same)[1] + 1)
        seed = _newest_id()
        if seed is None:
            return None
        return seed, ladder.gen_id(size, 1)   # first generation of this arch

    def run_forever(self) -> int:
        LOOP.mkdir(parents=True, exist_ok=True)
        self._say(f"train_forever up (pid {os.getpid()}, size {self.args.size}); "
                  f"newest is {_newest_id(self.args.size) or _newest_id() or '(none)'}, "
                  f"{_disk_free_gb():.0f} GB free")
        deadline = (time.time() + self.args.max_days * 86400
                    if self.args.max_days > 0 else None)

        while not self.stop:
            if deadline and time.time() > deadline:
                self.stop_reason = f"time budget of {self.args.max_days} days reached"
                break

            # Roll back any net that has gone bad since last loop.
            self._quarantine_corrupt_nets()

            nb = self._next_build()
            if nb is None:
                self.stop_reason = ("no usable gen*.safetensors in the checkpoint "
                                    "dir -- nothing to build on")
                self.write_status("stalled", {"reason": self.stop_reason})
                self._say(f"  {self.stop_reason}; waiting 10 min in case it appears")
                self._sleep(600, "no seed net")
                continue
            base, building = nb

            reason = self._plateau_reason()
            if reason:
                self.stop_reason = reason
                break

            if not self._ensure_disk():
                self.write_status("waiting_disk",
                                  {"reason": f"free space under "
                                             f"{self.args.min_disk_gb} GB floor"})
                self._say(f"  only {_disk_free_gb():.1f} GB free; waiting for space")
                self._sleep(900, "low disk")
                continue

            self.stage, self.progress = "starting", ""
            self.write_status("running")
            t0 = time.time()
            rc = self.run_generation(building)
            dt_min = (time.time() - t0) / 60

            # Success is decided by disk, not by ladder's exit code: the net named
            # `building` is a real container iff the generation landed.
            if ladder.is_real_safetensors(ladder.CKPT / f"{building}.safetensors"):
                self.state["consecutive_failures"] = 0
                self.state["last_error"] = ""
                if building not in self.state["gens_built_this_run"]:
                    self.state["gens_built_this_run"].append(building)
                self._prune_replays(self.args.keep_replays)
                self._say(f"  published {building} in {dt_min:.0f} min")
                self.write_status("running")
                self.save_state()
            elif self.stop or rc == 130:
                break
            else:
                # No new generation. Retry with backoff; ladder.py resumes rather
                # than restarts, so nothing already done is repeated.
                self.state["consecutive_failures"] += 1
                self.state["last_error"] = (f"{building} did not advance "
                                            f"(ladder exit {rc})")
                self._say(f"  {self.state['last_error']}; "
                          f"failure #{self.state['consecutive_failures']}")
                self._self_repair(base)
                self.save_state()
                back = min(1800, 60 * 2 ** (self.state["consecutive_failures"] - 1))
                self._sleep(back, f"retry after exit {rc}")

        return self._finish()

    def _self_repair(self, base: str) -> None:
        self._quarantine_corrupt_nets()
        # After the second straight failure, suspect the replay the current build
        # depends on -- the self-play of `base`. Only quarantine it if it actually
        # fails the integrity check, so a transient train/export problem never
        # throws away good self-play.
        if self.state["consecutive_failures"] >= 2:
            replay = DATA / f"replay-{base}"
            if replay.exists() and not _replay_ok(replay):
                self._quarantine_replay(replay)

    def _finish(self) -> int:
        if self.stop_reason and self.stop_reason.startswith("converged"):
            state = "converged"
        elif self.stop:
            state = "interrupted"
        else:
            state = "stopped"
        self.stage, self.building, self.progress = "idle", None, ""
        self.write_status(state, {"stop_reason": self.stop_reason})
        self.save_state()
        self._say(f"\n  {state}: {self.stop_reason or 'stopped'}")
        return 130 if state == "interrupted" else 0


def main() -> int:
    ap = argparse.ArgumentParser(
        description="Unattended, self-healing supervisor around tools/ladder.py.",
        formatter_class=argparse.RawDescriptionHelpFormatter, epilog=__doc__)
    ap.add_argument("--games", type=int, default=8000, help="self-play games/gen [8000]")
    ap.add_argument("--steps", type=int, default=4000, help="training steps/gen [4000]")
    ap.add_argument("--blocks-fast", type=int, default=100)
    ap.add_argument("--blocks-deep", type=int, default=40)
    ap.add_argument("--concurrency", type=int, default=32)
    ap.add_argument("--selfplay-concurrency", type=int, default=24)
    ap.add_argument("--size", choices=["small", "main"], default="small",
                    help="network architecture to train [small]. Launch a main "
                         "campaign with --size main --fresh once the small ladder "
                         "has converged; the first main generation trains from "
                         "scratch on the small ladder's self-play.")
    ap.add_argument("--races", default=None,
                    help="comma list from prev,anchor,champ,greedy passed to "
                         "ladder [default: let ladder choose by size -- main runs "
                         "prev,anchor and skips the pricey 8,192-sim races]")
    ap.add_argument("--keep-replays", type=int, default=4,
                    help="how many recent replay-gen* dirs to keep [4]")
    ap.add_argument("--min-disk-gb", type=float, default=20.0,
                    help="pause building if free space drops under this [20]")
    ap.add_argument("--max-days", type=float, default=0.0,
                    help="also stop after this many days [0 = only on plateau]")
    ap.add_argument("--min-gens", type=int, default=2,
                    help="build at least this many generations before a plateau "
                         "can stop the run [2]")
    ap.add_argument("--fresh", action="store_true",
                    help="ignore a saved state file and start a new campaign")
    ap.add_argument("--status", action="store_true",
                    help="print the live status JSON and exit")
    args = ap.parse_args()

    if args.status:
        if STATUS.exists():
            print(STATUS.read_text())
            return 0
        print(json.dumps({"state": "not running", "note": f"no {STATUS}"}))
        return 0

    return Supervisor(args).run_forever()


if __name__ == "__main__":
    sys.exit(main())
