#!/usr/bin/env python3
"""Free disk space on the Mac by deleting what mtg/ can do without.

usage: python3.12 mtg/tools/make_room.py                # say what would go, delete nothing
       python3.12 mtg/tools/make_room.py --go           # if less than 50 GB is free: delete until 100 GB is
       python3.12 mtg/tools/make_room.py --free-gb      # print the free space

The user's rule (2026-12-22): below 50 GB free, pause, clean up, then go on; never delete anything outside mtg/.
lab_queue.py runs this by itself on the Mac. Exit code: 0 there is room, 4 still less than 50 GB.

What goes, in this order, stopping as soon as there is enough:
  1. compiler caches and compiled packages not written for a day
  2. all compiler caches
  3. all test and tool builds (target.nosync/debug and /tool); the next build of each starts from nothing
  4. saved nets of finished runs, thinned: kept are the first of every hundred iterations, the last five, every
     net an eval of the run used, and every net named in our code, notes or experiment records
  5. recorded games of finished runs, except each run's newest fifty files

What never goes: anything outside target.nosync and data.nosync/runs (so no human data, records, reports, sweep files
or source), finished programs, a run's settings, logs, evals, averaged nets, training state or pinned programs, and
runs that are going, are waiting in a queue, or were written to in the last two days.

Steps 1 to 3 are skipped while anything compiles. Each path is checked again right before it goes: it must lie inside
the two folders once links are resolved, must not be a link itself, and git must not know it. Every deletion is
written to data.nosync/deleted.log.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
MTG = REPO / "mtg"
LOW_GB, ENOUGH_GB = 50, 100
DAY = 86400
KEEP_LAST_NETS, KEEP_EVERY, KEEP_GAMES = 5, 100, 50


def free_gb() -> float:
    return shutil.disk_usage(MTG).free / 1e9


def tree(p: Path) -> tuple:
    """(bytes on disk, newest write) of a file or folder; links are not followed."""
    if not p.is_dir() or p.is_symlink():
        st = p.lstat()
        return st.st_blocks * 512, st.st_mtime
    size = newest = 0
    for d, _, files in os.walk(p):
        for f in files:
            try:
                st = os.lstat(os.path.join(d, f))
            except OSError:
                continue
            size += st.st_blocks * 512
            newest = max(newest, st.st_mtime)
    return size, newest or p.lstat().st_mtime


def compiling() -> bool:
    out = subprocess.run(["ps", "-axo", "comm="], capture_output=True, text=True).stdout
    return any(os.path.basename(l.strip()) in ("cargo", "rustc", "cargo-nextest") for l in out.splitlines())


def zones() -> list:
    return [MTG / "target.nosync", MTG / "data.nosync" / "runs"]


def allowed(p: Path) -> bool:
    """The last check before a deletion: truly inside a zone, no link, unknown to git."""
    if p.is_symlink() or not p.exists():
        return False
    real, mtg = Path(os.path.realpath(p)), Path(os.path.realpath(MTG))
    if mtg not in real.parents:
        return False
    for z in zones():
        z = Path(os.path.realpath(z))
        if mtg in z.parents and len(real.relative_to(z).parts if z in real.parents else ()) >= 1:
            break
    else:
        return False
    known = subprocess.run(["git", "ls-files", "--", str(real)], cwd=REPO, capture_output=True, text=True)
    return known.returncode == 0 and not known.stdout.strip()


# ---------------------------------------------------------------- what could go

def subdirs(p: Path) -> list:
    return [x for x in p.iterdir() if x.is_dir() and not x.is_symlink()] if p.is_dir() else []


def builds(step: int):
    t = MTG / "target.nosync"
    if step == 3:
        return [x for name in ("debug", "tool") for x in subdirs(t / name)]
    out = []
    for profile in subdirs(t):
        out += subdirs(profile / "incremental")
        if step == 1:
            for package in subdirs(profile / "build"):
                out += subdirs(package)
    return [p for p in out if step == 2 or time.time() - tree(p)[1] > DAY]


def named_nets() -> set:
    """Nets that code, notes or records name, as (run, iteration)."""
    out = set()
    pat = re.compile(r"runs/([\w.-]+)/nets/(i\d+)")
    for root in (MTG / "tools", MTG / "ai", MTG / "aky", MTG / "room", MTG / "research", REPO / "selfplay", REPO / "experiments"):
        for d, dirs, files in os.walk(root):
            dirs[:] = [x for x in dirs if not x.endswith(".nosync") and x not in (".git", "__pycache__")]
            for f in files:
                if f.endswith((".py", ".md", ".json", ".sh", ".rs", ".txt", ".csv")):
                    out |= set(pat.findall(Path(d, f).read_text(errors="replace")))
    texts = list(MTG.glob("*.md")) + list((MTG / "data.nosync/holiday").glob("*.md"))
    texts += [p for p in (MTG / "data.nosync/runs").glob("*/config.json")]
    texts += [p for p in (MTG / "data.nosync/runs").glob("*/queue/**/*.json")]
    for p in texts:
        out |= set(pat.findall(p.read_text(errors="replace")))
    return out


def finished_runs() -> list:
    sys.path.insert(0, str(REPO / "selfplay/tools"))
    import trainctl
    root, out = MTG / "data.nosync/runs", []
    waiting = " ".join(p.read_text(errors="replace") for p in root.glob("*/queue/*/*.json") if not p.with_suffix(".done").exists())
    for rd in subdirs(root):
        try:
            fresh = max((rd / n).stat().st_mtime for n in ("status.json", "log.jsonl", "config.json") if (rd / n).exists())
        except ValueError:
            continue  # not a run
        going = trainctl.running(rd)
        try:
            # A run another computer owns: this is its mirror, and pulling would only bring the files back.
            mine = (rd / "OWNER").read_text().strip() == trainctl.load_cfg()["name"]
        except OSError:
            mine = True
        if mine and not going and time.time() - fresh > 2 * DAY and not re.search(rf"runs/{re.escape(rd.name)}\b", waiting):
            out.append(rd)
    return out


def old_nets() -> list:
    named, out = named_nets(), []
    for rd in finished_runs():
        nets = sorted(p for p in (rd / "nets").glob("i*.safetensors") if re.fullmatch(r"i\d+", p.stem))
        evals = {m for p in (rd / "eval").glob("*") for m in re.findall(r"i\d{5,}", p.name)}
        # By iteration number, not by place in the list: a second clean-up must not thin what the first one kept.
        first = {}
        for p in nets:
            first.setdefault(int(p.stem[1:]) // KEEP_EVERY, p)
        kept = set(first.values()) | set(nets[-KEEP_LAST_NETS:])
        out += [p for p in nets if p not in kept and p.stem not in evals and (rd.name, p.stem) not in named]
    return out


def old_games() -> list:
    out = []
    for rd in finished_runs():
        files = sorted((p for p in (rd / "games").glob("*") if p.is_file()), key=lambda p: (p.stat().st_mtime, p.name))
        out += files[:-KEEP_GAMES]
    return out


STEPS = [("compiler caches and packages not written for a day", lambda: builds(1), True),
         ("all compiler caches", lambda: builds(2), True),
         ("all test and tool builds", lambda: builds(3), True),
         ("nets of finished runs, thinned", old_nets, False),
         ("old recorded games of finished runs", old_games, False)]


# ---------------------------------------------------------------- do it

def delete(p: Path) -> bool:
    if not allowed(p):
        print(f"  left alone (not allowed): {p}")
        return False
    if p.is_dir():
        shutil.rmtree(p, ignore_errors=True)
    else:
        p.unlink(missing_ok=True)
    return not p.exists()


def make_room(go: bool, low=LOW_GB, enough=ENOUGH_GB) -> bool:
    start = free_gb()
    print(f"{start:.0f} GB free; the limit is {low} GB")
    if go and start >= low:
        return True
    log = MTG / "data.nosync/deleted.log"
    for title, find, build in STEPS:
        if go and free_gb() >= enough:
            break
        if build and compiling():
            print(f"- {title}: skipped, something is compiling")
            continue
        size = n = 0
        for p in find():
            if go and free_gb() >= enough:
                break
            s = tree(p)[0]
            if go:
                if not delete(p):
                    continue
                with open(log, "a") as f:
                    f.write(f"{time.strftime('%F %T')}\t{s}\t{p.relative_to(MTG)}\n")
            size, n = size + s, n + 1
        print(f"- {title}: {'deleted' if go else 'could free'} {size / 1e9:.1f} GB ({n})")
    if go:
        print(f"now {free_gb():.0f} GB free")
    return free_gb() >= low


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--go", action="store_true")
    ap.add_argument("--free-gb", action="store_true")
    a = ap.parse_args()
    if a.free_gb:
        print(f"{free_gb():.0f}")
        return
    if sys.platform != "darwin" and a.go:
        sys.exit("only for the Mac")
    sys.exit(0 if make_room(a.go) else 4)


if __name__ == "__main__":
    main()
