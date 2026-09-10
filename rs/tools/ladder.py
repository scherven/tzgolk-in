#!/usr/bin/env python3
"""One turn of the self-play -> train -> export -> measure loop.

Run it and it advances the ladder by exactly one generation: self-play with
the newest net, train the next one from those games, export it, then race it
four ways. Run it again and it does the same thing with the net it just made.

    tools/ladder.py                # advance one generation
    tools/ladder.py --report       # print the ladder so far, run nothing
    tools/ladder.py --dry-run      # say what it would do, run nothing

**Every stage is idempotent and resumable.** Each one checks what is already
on disk and skips or continues rather than redoing it, so an interrupted run
is restarted by running the same command again. Ctrl-C stops the current child
cleanly and reports what is finished. Nothing lives only in memory.

**The four races, and why these four.**  A ladder measured only against its own
previous rung drifts: the comparisons are not transitive, so three generations
each beating the last by 2.7 points do not add up to 8. So each generation is
raced against a moving reference *and* fixed ones:

  vs the previous generation   did this turn of the loop help
  vs p2000                     a fixed net anchor, raced forever
  vs mcts:8192:heuristic       the pre-network champion, at matched simulations
  vs heuristic:full            the ladder rung the whole project is quoted on

The last two are at 8,192 simulations, where the agent actually ships, because
the net's edge has shrunk with budget before (+5.07 at 2,048 against +1.76 at
8,192 for an earlier blend). Block is the independent unit; the null win rate
is 25%, not 50%.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import shutil
import signal
import struct
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
CKPT = REPO / "data" / "net" / "ckpt"
RACES = REPO / "data" / "races"
LEDGER = RACES / "LADDER.jsonl"
PINNED = RACES / "bin"

# The fixed references. These must never change, or the ladder stops meaning
# anything: a moving baseline turns "we got better" into "it got worse".
ANCHOR_NET = "p2000"
OLD_CHAMPION = "mcts:8192:heuristic:deeper"
GREEDY = "heuristic:full"

FAST_SIMS, DEEP_SIMS = 2048, 8192
FAST_FLAGS, DEEP_FLAGS = "cp=0.06,pri=eval", "deeper,pri=eval"


# ------------------------------------------------------------- small helpers


def say(msg: str = "") -> None:
    print(msg, flush=True)


def net_spec(base: str, sims: int) -> str:
    flags = FAST_FLAGS if sims == FAST_SIMS else DEEP_FLAGS
    return f"mcts:{sims}:data/net/ckpt/{base}.safetensors@0.5:{flags}"


def is_real_safetensors(path: Path) -> bool:
    """safetensors is an 8-byte little-endian header length then that much JSON.

    `export.py` falls back to its own `.tzw` container -- a *4*-byte length --
    when the `safetensors` module is missing, and still writes it to whatever
    `--out` names. So a file called `.safetensors` can quietly not be one, and
    `net.rs` reports it as "header length runs past the end of the file". Check
    the container, not the extension.
    """
    try:
        with path.open("rb") as f:
            head = f.read(8)
        if len(head) < 8:
            return False
        n = struct.unpack("<Q", head)[0]
        return 0 < n < path.stat().st_size
    except OSError:
        return False


def find_python(module: str, why: str) -> str:
    """An interpreter that can import `module`.

    torch and safetensors live under different interpreters on this machine and
    there is no single one with both, which is exactly the sort of thing that
    silently produces a corrupt artifact three stages later.
    """
    seen = []
    for cand in ("python3", "python3.10", "python3.11", "python3.12",
                 "/usr/local/bin/python3.12",
                 "/Library/Frameworks/Python.framework/Versions/3.10/bin/python3"):
        exe = shutil.which(cand) or (cand if Path(cand).is_file() else None)
        if not exe or exe in seen:
            continue
        seen.append(exe)
        r = subprocess.run([exe, "-c", f"import {module}"], capture_output=True)
        if r.returncode == 0:
            return exe
    sys.exit(f"no interpreter here can import {module} ({why}).\n"
             f"  tried: {', '.join(seen)}\n"
             f"  fix:   python3 -m pip install --user {module}")


def games_in(replay: Path) -> int:
    m = replay / "manifest.json"
    if not m.exists():
        return 0
    try:
        return int(json.loads(m.read_text())["games"])
    except (json.JSONDecodeError, KeyError, ValueError):
        return 0


def blocks_in(path: Path) -> list[dict]:
    if not path.exists():
        return []
    out = []
    for line in path.read_text().splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line))
        except json.JSONDecodeError:
            pass          # a half-written final line from a killed flush
    return out


@dataclass
class Stat:
    n: int
    mean: float
    ci: float

    @classmethod
    def of(cls, xs: list[float]) -> "Stat":
        n = len(xs)
        if n < 2:
            return cls(n, xs[0] if xs else float("nan"), float("nan"))
        m = sum(xs) / n
        sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1))
        return cls(n, m, 1.96 * sd / math.sqrt(n))

    @property
    def clear_of_zero(self) -> bool:
        return self.n >= 2 and abs(self.mean) > self.ci


def summarise(path: Path) -> Stat:
    return Stat.of([b["centred"] for b in blocks_in(path)])


# --------------------------------------------------------------- the ladder


def newest_gen() -> tuple[int, str]:
    """The highest gen number with a usable exported net."""
    best = None
    for p in CKPT.glob("gen*.safetensors"):
        m = re.fullmatch(r"gen(\d+)", p.stem)
        if m and is_real_safetensors(p):
            n = int(m.group(1))
            if best is None or n > best:
                best = n
    if best is None:
        sys.exit(f"no exported gen*.safetensors in {CKPT}; nothing to build on")
    return best, f"gen{best:04d}"


def pin_arena() -> Path:
    """Race on a private copy, never `target/release/arena`.

    `mcts.rs` once changed 830 lines between two pins and `--agent mcts:...`
    silently meant two different searches; 0 of 44 shared-seed rows matched.
    A ladder spans days, so this matters more here than anywhere.
    """
    PINNED.mkdir(parents=True, exist_ok=True)
    live = REPO / "target" / "release" / "arena"
    if not live.exists():
        sys.exit("missing target/release/arena -- cargo build --release")
    pinned = PINNED / "arena"
    stamp = PINNED / "arena.sha"
    import hashlib
    h = hashlib.sha256(live.read_bytes()).hexdigest()[:16]
    if not pinned.exists():
        shutil.copy2(live, pinned)
        stamp.write_text(h + "\n")
        say(f"  pinned arena {h}")
    else:
        old = stamp.read_text().strip() if stamp.exists() else "?"
        if old != h:
            say(f"  note: target/release/arena is now {h}, the ladder is pinned "
                f"at {old}.")
            say(f"        Keeping the pin. Delete {pinned} to re-pin, but every "
                f"earlier rung was measured with the old one.")
    return pinned


class Runner:
    """Runs children, forwarding Ctrl-C so each one flushes and exits."""

    def __init__(self) -> None:
        self.stopping = False
        self.proc: subprocess.Popen | None = None
        signal.signal(signal.SIGINT, self._on_sigint)

    def _on_sigint(self, _s, _f) -> None:
        if self.stopping and self.proc:
            self.proc.kill()
            return
        self.stopping = True
        say("\n  stopping -- letting the current step flush; Ctrl-C again to kill")
        if self.proc:
            self.proc.send_signal(signal.SIGINT)

    def run(self, cmd: list[str], label: str) -> int:
        if self.stopping:
            return 130
        say(f"\n=== {label}")
        say("  " + " ".join(f"'{c}'" if " " in c or "," in c else c for c in cmd))
        t0 = time.time()
        self.proc = subprocess.Popen(cmd, cwd=REPO)
        rc = self.proc.wait()
        self.proc = None
        say(f"  [{label}] exit {rc} after {(time.time() - t0) / 60:.1f} min")
        return rc


def main() -> int:
    ap = argparse.ArgumentParser(
        description="Advance the self-play ladder by one generation.",
        formatter_class=argparse.RawDescriptionHelpFormatter, epilog=__doc__)
    ap.add_argument("--games", type=int, default=8000, help="self-play games [8000]")
    ap.add_argument("--steps", type=int, default=4000, help="training steps [4000]")
    ap.add_argument("--blocks-fast", type=int, default=100,
                    help="blocks for the 2,048-simulation races [100]")
    ap.add_argument("--blocks-deep", type=int, default=40,
                    help="blocks for the 8,192-simulation races [40]")
    ap.add_argument("--concurrency", type=int, default=32)
    ap.add_argument("--selfplay-concurrency", type=int, default=24)
    ap.add_argument("--skip-selfplay", action="store_true",
                    help="train on whatever games are already there")
    ap.add_argument("--report", action="store_true", help="print the ladder, run nothing")
    ap.add_argument("--dry-run", action="store_true", help="say what would run")
    args = ap.parse_args()

    RACES.mkdir(parents=True, exist_ok=True)

    if args.report:
        report()
        return 0

    gen, base = newest_gen()
    nxt, nxt_base = gen + 1, f"gen{gen + 1:04d}"
    replay = REPO / "data" / f"replay-{base}"

    say()
    say(f"  newest net   : {base}")
    say(f"  building     : {nxt_base}")
    say(f"  self-play    : {args.games} games with {base} -> {replay.name} "
        f"({games_in(replay)} already there)")
    say(f"  races        : vs {base} and {ANCHOR_NET} at {FAST_SIMS} "
        f"({args.blocks_fast} blocks);")
    say(f"                 vs {OLD_CHAMPION} and {GREEDY} at {DEEP_SIMS} "
        f"({args.blocks_deep} blocks)")

    if args.dry_run:
        say("\n  --dry-run: nothing was run")
        return 0

    torch_py = find_python("torch", "training")
    st_py = find_python("safetensors", "exporting")
    say(f"  train with   : {torch_py}")
    say(f"  export with  : {st_py}")
    arena = pin_arena()

    r = Runner()

    # 1 -- self-play. No --resume flag; the shard directory is the state, so
    #      ask for whatever is still missing and offset the seeds past it.
    done = games_in(replay)
    if not args.skip_selfplay and done < args.games:
        rc = r.run([str(REPO / "target/release/selfplay"),
                    "--agent", net_spec(base, FAST_SIMS),
                    "--games", str(args.games - done),
                    "--concurrency", str(args.selfplay_concurrency),
                    "--out", str(replay), "--gen", str(gen),
                    "--seed", str(1_000_000 + done)],
                   f"self-play {args.games - done} games with {base}")
        if rc != 0 and not r.stopping:
            say("  self-play failed; stopping")
            return 1
    else:
        say(f"\n=== self-play: {done} games already on file, skipping")
    if r.stopping:
        report()
        return 130

    # 2 -- train. Warm-started: without --init each generation throws away the
    #      one before it and the ladder restarts from noise every turn.
    if not (CKPT / f"{nxt_base}.pt").exists():
        rc = r.run([torch_py, "train/train.py", "--replay", str(replay),
                    "--out", str(CKPT), "--gen", str(nxt), "--steps", str(args.steps),
                    "--init", str(CKPT / base)],
                   f"train {nxt_base} ({args.steps} steps, warm start from {base})")
        if rc != 0 and not r.stopping:
            return 1
    else:
        say(f"\n=== train: {nxt_base}.pt exists, skipping")
    if r.stopping:
        report()
        return 130

    # 3 -- export, then check the container rather than trusting the filename.
    out = CKPT / f"{nxt_base}.safetensors"
    if not is_real_safetensors(out):
        rc = r.run([st_py, "train/export.py", "--ckpt", str(CKPT / nxt_base),
                    "--out", str(out)], f"export {nxt_base}")
        if rc != 0:
            return 1
        if not is_real_safetensors(out):
            say(f"\n  {out} is not a safetensors container -- export fell back to "
                f".tzw,\n  which src/net.rs cannot read. Install safetensors for "
                f"{st_py} and retry.")
            return 1
    else:
        say(f"\n=== export: {out.name} is a valid safetensors, skipping")

    # 4 -- the four races. Each is resumable and has exactly one writer.
    races = [
        ("prev",   net_spec(nxt_base, FAST_SIMS), net_spec(base, FAST_SIMS),
         args.blocks_fast, f"{nxt_base} vs {base} (did this turn help)"),
        ("anchor", net_spec(nxt_base, FAST_SIMS), net_spec(ANCHOR_NET, FAST_SIMS),
         args.blocks_fast, f"{nxt_base} vs {ANCHOR_NET} (the fixed net anchor)"),
        ("champ",  net_spec(nxt_base, DEEP_SIMS), OLD_CHAMPION,
         args.blocks_deep, f"{nxt_base} vs the pre-network champion"),
        ("greedy", net_spec(nxt_base, DEEP_SIMS), GREEDY,
         args.blocks_deep, f"{nxt_base} vs {GREEDY} (the ladder rung)"),
    ]
    for tag, cand, baseline, blocks, label in races:
        path = RACES / f"{nxt_base}-{tag}.jsonl"
        have = len(blocks_in(path))
        if have >= blocks:
            say(f"\n=== race {tag}: {have} blocks on file, skipping")
            continue
        rc = r.run([str(arena), "--candidate", cand, "--baseline", baseline,
                    "--games", str(blocks * 4), "--concurrency", str(args.concurrency),
                    "--out", str(path), "--resume"], f"race {tag} -- {label}")
        if r.stopping:
            break
        if rc != 0:
            say(f"  race {tag} exited {rc}; carrying on with the rest")

    record(nxt_base, base)
    report()
    say(f"\n  Run this again to build gen{nxt + 1:04d} from {nxt_base}.")
    return 0


def record(gen_base: str, prev_base: str) -> None:
    row = {"gen": gen_base, "prev": prev_base, "when": time.strftime("%Y-%m-%dT%H:%M:%S")}
    for tag in ("prev", "anchor", "champ", "greedy"):
        s = summarise(RACES / f"{gen_base}-{tag}.jsonl")
        if s.n:
            row[tag] = {"blocks": s.n, "mean": round(s.mean, 3), "ci": round(s.ci, 3)}
    with LEDGER.open("a") as f:
        f.write(json.dumps(row) + "\n")
        f.flush()


def report() -> None:
    say()
    say("  ladder                                  vs prev        vs p2000       "
        "vs champion    vs heuristic:full")
    say("  " + "-" * 104)
    seen: dict[str, dict] = {}
    for row in blocks_in(LEDGER):          # same tolerant reader
        seen[row["gen"]] = row             # last write per generation wins
    if not seen:
        say("  nothing recorded yet")
        return
    for gen in sorted(seen):
        row = seen[gen]
        cells = []
        for tag in ("prev", "anchor", "champ", "greedy"):
            c = row.get(tag)
            if not c:
                cells.append(f"{'--':>14}")
            else:
                mark = " " if abs(c["mean"]) > c["ci"] else "?"
                cells.append(f"{c['mean']:+7.2f}±{c['ci']:.2f}{mark}{c['blocks']:>3}")
        say(f"  {gen:<38}" + " ".join(cells))
    say("  " + "-" * 104)
    say("  each cell is centred score ± 95% CI, then blocks. `?` means the interval")
    say("  straddles zero -- not an improvement, however good the number looks.")
    say("  Stopping rule: two consecutive generations with `?` in the `vs prev`")
    say("  column at full blocks means the loop has stopped paying.")


if __name__ == "__main__":
    sys.exit(main())
