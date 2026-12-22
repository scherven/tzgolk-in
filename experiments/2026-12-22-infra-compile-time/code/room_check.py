#!/usr/bin/env python3.12
"""Do rooms behave the same under two builds? room_check.py BIN_DIR_A BIN_DIR_B OUT

The same rooms from the same seeds with every kind of agent we use, with --trace (what the visualizer reads), then audit and replay of the log.
Compares every line of the logs except clock times and one debug text whose order is random. About two minutes with 2 threads.
"""
import hashlib, json, os, re, subprocess, sys, time
from pathlib import Path
REPO = next(p for p in Path(__file__).resolve().parents if (p / "selfplay").is_dir() and (p / "mtg").is_dir())
D = REPO / "mtg/data.nosync"; out = Path(sys.argv[3]); out.mkdir(parents=True, exist_ok=True)
ENV = {**os.environ, "MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": str(D / "runs/bridge/decks/current.jsonl"), "MTG_DECK_MODEL": str(D / "bridge/s-current.json"), "MTG_PHASE": str(REPO / "mtg/phase.nosync")}
CLOCK = ("secs", "ms", "time", "elapsed", "wall")


def clean(x):
    if isinstance(x, dict):
        # t.waiting is a debug text that prints a hash map (who may block whom) in an order that changes from run to run,
        # cut at a fixed length: compare its first word. The choices themselves are in the other fields.
        x = {k: re.match(r"\w*", v)[0] if k == "waiting" and isinstance(v, str) else v for k, v in x.items()}
        return {k: clean(v) for k, v in x.items() if not any(k == c or k.endswith("_" + c) for c in CLOCK)}
    return [clean(v) for v in x] if isinstance(x, list) else x


CASES = {"heuristic": ("room", "random*2,heuristic*6", 1), "phase": ("mtg", "phase:hard*4,heuristic*4", 1)}
bad = 0
for name, (exe, agents, rooms) in CASES.items():
    seen = []
    for i, b in enumerate(sys.argv[1:3]):
        f = out / f"{name}-{i}.jsonl"; f.unlink(missing_ok=True); t = time.time()
        p = subprocess.run([f"{b}/{exe}", "run", "--format", "set:FDN", "--agents", agents, "--rooms", str(rooms), "--seed", "4242", "--threads", "2", "--trace", "--phase", str(REPO / "mtg/phase.nosync"), "--out", str(f)], env=ENV, capture_output=True, text=True)
        if p.returncode:
            sys.exit(f"{name} {b}: {p.stderr[-800:]}")
        lines = sorted(json.dumps(clean(json.loads(l)), sort_keys=True) for l in open(f))
        more = [subprocess.run([f"{b}/{exe}", *c], env=ENV, capture_output=True, text=True) for c in (["audit", str(f)], ["replay", str(f), "--games", "5", "--phase", str(REPO / "mtg/phase.nosync")])]
        seen.append((hashlib.sha1("\n".join(lines).encode()).hexdigest()[:12], len(lines), *(m.returncode for m in more)))
        print(name, Path(b).name, seen[-1], f"{f.stat().st_size / 1e6:.1f} MB, {time.time() - t:.0f} s", more[1].stdout.strip().splitlines()[-1:], flush=True)
    bad += seen[0] != seen[1]
    print(name, "EQUAL" if seen[0] == seen[1] else "DIFFERENT", flush=True)
sys.exit(bad)
