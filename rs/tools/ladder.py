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
import atexit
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

# A generation under construction lives here and is moved into CKPT only once
# it is trained, exported and verified to be a real safetensors container. The
# name starts with a dot so `newest_gen`'s glob cannot see it: a half-trained
# net that the next run picks up as "newest" would poison every rung after it.
PENDING = CKPT / ".pending"

try:
    from tqdm import tqdm
except ImportError:                          # progress bars are a nicety
    tqdm = None

# The fixed references. These must never change, or the ladder stops meaning
# anything: a moving baseline turns "we got better" into "it got worse".
ANCHOR_NET = "p2000"
OLD_CHAMPION = "mcts:8192:heuristic:deeper"
GREEDY = "heuristic:full"

FAST_SIMS, DEEP_SIMS = 2048, 8192
FAST_FLAGS, DEEP_FLAGS = "cp=0.06,pri=eval", "deeper,pri=eval"


# ---------------------------------------------------------------- quarantine


def discard_pending() -> None:
    """Delete the half-built generation, if any.

    Registered with `atexit` as well as called on the interrupt path, so it
    runs whether the script is stopped, crashes, or exits with an error. The
    self-play *games* are never discarded: every game in a shard is complete
    and flushed as it lands, so the directory is valid however it was stopped,
    and it is the expensive part -- hours, against minutes for the training.
    """
    if PENDING.exists() and any(PENDING.iterdir()):
        names = sorted(p.name for p in PENDING.iterdir())
        shutil.rmtree(PENDING, ignore_errors=True)
        say(f"\n  discarded the unfinished generation: {', '.join(names)}")
    elif PENDING.exists():
        shutil.rmtree(PENDING, ignore_errors=True)


def publish_pending(gen_base: str) -> None:
    """Move a finished generation into the checkpoint directory, atomically.

    `os.replace` per file, after the container check has already passed, so
    there is no window in which `newest_gen` can see a partial net.
    """
    CKPT.mkdir(parents=True, exist_ok=True)
    moved = []
    for src in sorted(PENDING.glob(f"{gen_base}.*")):
        dst = CKPT / src.name
        os.replace(src, dst)
        moved.append(dst.name)
    say(f"\n  published {gen_base}: {', '.join(moved)}")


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


def parse_gen(name: str) -> tuple[str, int] | None:
    """(architecture, number) from a generation id.

    `gen0025` is the small ladder; `genm0001` is the main ladder, numbered from
    one so the `m` makes the architecture obvious at a glance. Returns None for
    anything that is not a generation id (p2000, ft-champ, ...).
    """
    m = re.fullmatch(r"gen(m?)(\d+)", name)
    return ("main" if m.group(1) else "small", int(m.group(2))) if m else None


def gen_id(size: str, num: int) -> str:
    return f"gen{'m' if size == 'main' else ''}{num:04d}"


def net_size(base: str) -> str | None:
    """"small" or "main" from a checkpoint's recorded width, or None if it cannot
    be read. Torch-free: reads only the safetensors metadata header, so ladder
    stays a pure-stdlib script. Widths are `arch.py`'s: SMALL is 384, MAIN 512.
    """
    p = CKPT / f"{base}.safetensors"
    try:
        with p.open("rb") as f:
            n = struct.unpack("<Q", f.read(8))[0]
            meta = json.loads(f.read(n)).get("__metadata__", {})
        return {384: "small", 512: "main"}.get(int(meta.get("width", 0)))
    except (OSError, ValueError, json.JSONDecodeError, struct.error):
        return None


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


def newest_gen(size: str) -> tuple[str, bool]:
    """The net to build the next `size` generation on, and whether that is a
    same-architecture warm start (True) or a cross-size seed (False).

    Prefers the newest usable net of the requested architecture -- that is the
    warm-start base. If there is none yet (the first generation of a new
    architecture) it seeds from the newest net of any size and reports False, so
    `main` trains from scratch off the strongest `small` net (arch.py).
    """
    same = None   # (num, id) of the requested size
    seed = None   # (num, id) of any size
    for p in CKPT.glob("gen*.safetensors"):
        pg = parse_gen(p.stem)
        if pg is None or not is_real_safetensors(p):
            continue
        s, n = pg
        if seed is None or n > seed[0]:
            seed = (n, p.stem)
        if s == size and (same is None or n > same[0]):
            same = (n, p.stem)
    if same is not None:
        return same[1], True
    if seed is not None:
        return seed[1], False
    sys.exit(f"no exported gen*.safetensors in {CKPT}; nothing to build on")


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


# Every stage already prints "done/total" of something; these turn each one
# into a bar rather than a scrolling wall. (counter, unit, extra) -- `extra`
# is whatever that stage says about itself that is worth watching go by.
PROGRESS = (
    (re.compile(r"\b(\d+)/(\d+)\s+games\b"), "game",
     re.compile(r"mean score\s+([-+]?[\d.]+)"), "score"),
    (re.compile(r"\bstep\s+(\d+)/(\d+)\b"), "step",
     re.compile(r"\bloss\s+([\d.]+)"), "loss"),
    (re.compile(r"\b(\d+)/(\d+)\s+blocks\b"), "block",
     re.compile(r"centred\s+([-+][\d.]+\s*\+/-\s*[\d.]+)"), "centred"),
)


class Runner:
    """Runs children, rendering their progress and forwarding Ctrl-C.

    Children report progress by rewriting one line with a carriage return, so
    their output is read as a stream and split on both `\r` and `\n`. Anything
    that is not a progress counter is echoed through -- an interrupted stage
    should not hide the error that interrupted it -- and the last lines are
    kept so a failure can show them after the bar is torn down.
    """

    def __init__(self) -> None:
        self.stopping = False
        self.proc = None
        self.tail: list[str] = []
        signal.signal(signal.SIGINT, self._on_sigint)

    def _on_sigint(self, _s, _f) -> None:
        if self.stopping and self.proc:
            self.proc.kill()
            return
        self.stopping = True
        say("\n  stopping -- letting the current step flush; Ctrl-C again to kill")
        if self.proc:
            try:
                self.proc.send_signal(signal.SIGINT)
            except ProcessLookupError:
                pass

    def _emit(self, line: str, bar) -> None:
        if bar is not None and tqdm is not None:
            tqdm.write(line)
        else:
            say(line)

    def run(self, cmd: list[str], label: str) -> int:
        if self.stopping:
            return 130
        say(f"\n=== {label}")
        say("  " + " ".join(f"'{c}'" if " " in c or "," in c else c for c in cmd))
        t0 = time.time()
        self.tail = []
        self.proc = subprocess.Popen(
            cmd, cwd=REPO, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, bufsize=0)

        bar = None
        buf = ""
        try:
            while True:
                chunk = os.read(self.proc.stdout.fileno(), 8192)
                if not chunk:
                    break
                buf += chunk.decode("utf-8", "replace")
                # Split on either terminator: progress rewrites with \r, real
                # output ends with \n, and a stage emits both.
                parts = re.split(r"[\r\n]", buf)
                buf = parts.pop()
                for raw in parts:
                    line = raw.rstrip()
                    if not line:
                        continue
                    hit = None
                    for pat, unit, xpat, xname in PROGRESS:
                        m = pat.search(line)
                        if m:
                            hit = (int(m.group(1)), int(m.group(2)), unit,
                                   xpat.search(line), xname)
                            break
                    if hit is None:
                        self.tail.append(line)
                        del self.tail[:-40]
                        self._emit("  " + line, bar)
                        continue
                    done, total, unit, xm, xname = hit
                    if tqdm is None:
                        self._emit("  " + line, None)
                        continue
                    if bar is None:
                        bar = tqdm(total=total, unit=" " + unit, leave=True,
                                   desc=f"  {label[:34]:<34}", dynamic_ncols=True,
                                   bar_format="{desc} {percentage:3.0f}%|{bar}| "
                                              "{n_fmt}/{total_fmt} [{elapsed}<{remaining}"
                                              "{postfix}]")
                    if total != bar.total:
                        bar.total = total
                    bar.update(max(0, done - bar.n))
                    if xm:
                        bar.set_postfix_str(f"{xname} {xm.group(1)}", refresh=False)
        finally:
            if bar is not None:
                bar.close()
            rc = self.proc.wait()
            self.proc = None

        say(f"  [{label}] exit {rc} after {(time.time() - t0) / 60:.1f} min")
        if rc not in (0, 130) and self.tail:
            say("  last output:")
            for line in self.tail[-12:]:
                say("    " + line)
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
    ap.add_argument("--races", default=None,
                    help="comma list from prev,anchor,champ,greedy to run "
                         "[small: all four; main: prev,anchor -- the 8,192-sim "
                         "champ/greedy are ~4x pricier and best left for the "
                         "final net]. prev is always kept (the stopping rule).")
    ap.add_argument("--concurrency", type=int, default=32)
    ap.add_argument("--selfplay-concurrency", type=int, default=24)
    ap.add_argument("--size", choices=["small", "main"], default="small",
                    help="network architecture to train [small]. Switching to "
                         "main trains the first main generation from scratch -- "
                         "arch.py: the swap to main is a retrain, not net "
                         "surgery; the small ladder's payoff is the strong "
                         "self-play data main then learns from.")
    ap.add_argument("--skip-selfplay", action="store_true",
                    help="train on whatever games are already there")
    ap.add_argument("--keep-partial", action="store_true",
                    help="keep a half-built generation in .pending instead of "
                         "discarding it (for debugging a failed train or export)")
    ap.add_argument("--report", action="store_true", help="print the ladder, run nothing")
    ap.add_argument("--dry-run", action="store_true", help="say what would run")
    args = ap.parse_args()

    RACES.mkdir(parents=True, exist_ok=True)
    if not args.keep_partial:
        atexit.register(discard_pending)
    discard_pending()          # anything left by a previous interrupted run

    if args.report:
        report()
        return 0

    # Warm-start only across matching architectures. Building main off a small
    # newest net is the size swap: train.py loads a checkpoint with a strict
    # state_dict, so a small net cannot seed a main one -- and by design it
    # should not (arch.py). The first main generation trains from scratch, and
    # the main line is numbered from one (genm0001) so the `m` marks it.
    base, warm_start = newest_gen(args.size)
    base_num = parse_gen(base)[1]
    nxt_num = base_num + 1 if warm_start else 1
    nxt_base = gen_id(args.size, nxt_num)
    replay = REPO / "data" / f"replay-{base}"

    say()
    say(f"  newest net   : {base}")
    say(f"  building     : {nxt_base}")
    say(f"  net size     : {args.size}" + ("" if warm_start else
        f"   (from scratch -- seeded off {base}, size swap)"))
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
                    "--out", str(replay), "--gen", str(base_num),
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

    # 2 and 3 -- train and export, both inside the quarantine directory. The
    #      generation does not exist as far as `newest_gen` is concerned until
    #      it is trained, exported AND verified to be a real container; stop
    #      anywhere in here and `discard_pending` removes it on the way out.
    #      Warm-started: without --init each generation throws away the one
    #      before it and the ladder restarts from noise every turn.
    PENDING.mkdir(parents=True, exist_ok=True)
    # --gen (the integer) drives the LR schedule and seeds; --name writes the
    # files under the generation id, so a main net is genm0001.pt/.safetensors.
    train_cmd = [torch_py, "train/train.py", "--replay", str(replay),
                 "--out", str(PENDING), "--gen", str(nxt_num), "--name", nxt_base,
                 "--steps", str(args.steps), "--size", args.size]
    if warm_start:
        train_cmd += ["--init", str(CKPT / base)]
        how = f"warm start from {base}"
    else:
        # The previous rung's contribution is the strong self-play it produced,
        # which this run trains on -- not its weights (arch.py).
        how = f"{args.size} from scratch, size swap off {base}"
    rc = r.run(train_cmd, f"train {nxt_base} ({args.steps} steps, {how})")
    if r.stopping:
        report()
        return 130
    if rc != 0:
        return 1

    pending_out = PENDING / f"{nxt_base}.safetensors"
    rc = r.run([st_py, "train/export.py", "--ckpt", str(PENDING / nxt_base),
                "--out", str(pending_out)], f"export {nxt_base}")
    if r.stopping:
        report()
        return 130
    if rc != 0:
        return 1
    if not is_real_safetensors(pending_out):
        say(f"\n  {pending_out.name} is not a safetensors container -- export fell "
            f"back to\n  .tzw, which src/net.rs cannot read. Install safetensors "
            f"for {st_py} and retry.")
        return 1

    # Only now does the generation exist.
    publish_pending(nxt_base)

    # 4 -- the races. Each is resumable and has exactly one writer.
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
    # Which races to run. `prev` is mandatory -- the stopping rule reads it. The
    # 8,192-sim `champ`/`greedy` cost ~4x a 2,048-sim race each and are best run
    # on the final net, so the main climb defaults to just prev + anchor; small
    # keeps all four. --races overrides either way.
    selected = ([t.strip() for t in args.races.split(",") if t.strip()]
                if args.races else
                ["prev", "anchor", "champ", "greedy"] if args.size == "small"
                else ["prev", "anchor"])
    if "prev" not in selected:
        selected = ["prev"] + selected      # never drop the stopping-rule race
    races = [rc for rc in races if rc[0] in selected]
    say(f"\n  races to run : {', '.join(rc[0] for rc in races)}")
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
    say(f"\n  Run this again to build {gen_id(args.size, nxt_num + 1)} from {nxt_base}.")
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
