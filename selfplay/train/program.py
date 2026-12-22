"""The game program of a run: which one it plays with, and what is written down about it.

A run keeps a copy of its program in RUN/bin and goes on with that, whatever is built later. `trainctl.py` decides when
another one is taken (ppo.py --repin); this module checks that the run can go on with it, and leaves no change unsaid:
each one is in ppo.log and in config.json, under "changes". "program" there is the current one.
"""
import hashlib
import json
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import trainctl  # noqa: E402

SPEC_KEPT = ("game", "rules_version", "encoder_version", "d_obs", "d_hidden", "n_actions", "max_players")  # a run's program may never change these


def check_program(run: Path, binary: Path, repin: bool) -> tuple[Path, Path, dict]:
    """(the program this run plays with, its place in the run's folder, its spec). Ends the process if the run can't go on
    with it. Writes nothing: another trainer may be at work in this folder."""
    name = trainctl.program({"bin": str(binary)})
    if (run / "config.json").exists():
        was = trainctl.program(json.loads((run / "config.json").read_text()))  # the path in it can be another system's
        if was and was != name:
            raise SystemExit(f"{run.name} was made with {was}; it can't go on with {name}, which is another program. Start a new run (--init takes the weights along)")
    pinned = run / "bin" / binary.name
    prog = pinned if pinned.exists() and not repin else binary
    r = subprocess.run([str(prog), "spec"], capture_output=True, encoding="utf-8", errors="replace")
    if r.returncode:
        raise SystemExit(f"{prog} spec ended with code {r.returncode}: {r.stderr.strip()[-600:]}")
    spec = json.loads(r.stdout)
    if (run / "spec.json").exists():
        old = json.loads((run / "spec.json").read_text())
        for k in SPEC_KEPT:
            if old[k] != spec[k]:
                raise SystemExit(f"spec changed since this run started: {k} {old[k]} -> {spec[k]}")
    return prog, pinned, spec


def take_program(run: Path, prog: Path, pinned: Path, spec: dict, say) -> dict:
    """Pin the program, so that a rebuild elsewhere can't change this run, and write down which one it is. Returns what
    config.json is to hold under "program"."""
    if prog != pinned and not (pinned.exists() and os.path.samefile(prog, pinned)):
        pinned.parent.mkdir(parents=True, exist_ok=True)
        tmp = pinned.with_name(pinned.name + ".tmp")
        shutil.copy2(prog, tmp)
        if pinned.exists():
            # Windows lets a program that is running (run_analyze.py) be renamed, but not deleted or replaced.
            os.replace(pinned, pinned.with_name(f"{pinned.name}.old-{int(time.time())}"))
        os.replace(tmp, pinned)
        for old in pinned.parent.glob(pinned.name + ".old-*"):
            try:
                old.unlink()
            except OSError:
                pass  # still running (Windows): the next change deletes it
    src = spec.get("sources")
    now = {"machine": os.environ.get("TRAINCTL_MACHINE") or socket.gethostname(), **({"sources": src} if src else {"sha256": hashlib.sha256(pinned.read_bytes()).hexdigest()})}
    said = lambda p: trainctl.describe(p["sources"]) if p.get("sources") else f"a build that doesn't say from what (sha256 {p['sha256'][:12]})" if p.get("sha256") else "an unknown build"
    cfg_path = run / "config.json"
    if not cfg_path.exists():
        say(f"program {pinned.name}: {said(now)}")
    else:
        cfg = json.loads(cfg_path.read_text())
        old = cfg.get("program") or {}
        same = trainctl.same_code(old.get("sources"), src) or bool(old.get("sha256")) and old.get("sha256") == now.get("sha256")
        if not old:
            say(f"program {pinned.name}: {said(now)}. The run hasn't written down which one it had before")
        elif not same:
            it = trainctl.iteration(run)
            say(f"THE PROGRAM CHANGED at iteration {it}: {pinned.name} was {said(old)}, now it is {said(now)}")
            cfg.setdefault("changes", []).append({"when": time.strftime("%F %T"), "iter": it, "program": {"from": old, "to": now}})
        if not old or not same or old.get("machine") != now["machine"]:
            cfg["program"] = now
            trainctl.atomic_write(cfg_path, json.dumps(cfg, indent=1) + "\n")
    if prog != pinned and trainctl.program({"bin": str(pinned)}) in trainctl.ENGINES:
        try:
            why = trainctl.behind(pinned)
        except (OSError, RuntimeError, ValueError, KeyError) as e:
            why = f"can't compare: {e}"
        if why:
            say(f"note: {pinned.name} isn't what the checkouts here would give now: {why}")
    return now
