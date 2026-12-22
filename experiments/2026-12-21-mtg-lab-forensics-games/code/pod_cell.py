#!/usr/bin/env python3
# Copied verbatim from mtg/tools/pod_cell.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""One more arm of the bridge run's final pod test (bridge_final.py): an agent
in seat 0 of 8-seat FDN rooms against seven heuristic seats, on the same room
seeds as the stored pod-*.jsonl arms, so arms can be compared room by room.

usage: python3.12 mtg/tools/pod_cell.py NAME AGENT [--rooms 1000] [--seed 9500]
       [--threads 6] [--out mtg/data.nosync/bridge/forensics]
       [--check mtg/data.nosync/bridge/final/pod-gae08.jsonl --check-agent SPEC]

AGENT is a room agent spec, e.g. net:pick=PATH+play=PATH ({repo} is filled
in). Settings (binary mtg8, environment, seed) copy bridge_final.py. Rooms are
appended to OUT/NAME.jsonl as they finish and a rerun continues, so a stopped
step loses at most the rooms in play. --check first replays the first 24 rooms
of a stored arm and reports whether every winner matches (the build and the
engine data are then the same as in the stored evaluation).

OUT/NAME.json: win rate of the agent, like bridge_final.py's room_wr.
"""
import argparse, json, os, subprocess, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from bridge_final import room_wr  # noqa: E402

REPO = Path(__file__).resolve().parents[2]
D = REPO / "mtg/data.nosync"


def rooms_run(binary, agents, f, rooms, seed, threads, env):
    done = lambda: sum(1 for l in open(f) if l.strip().endswith("}")) if f.exists() else 0
    while done() < rooms:
        n = min(rooms, done() + 100)
        subprocess.run([str(binary), "run", "--format", "set:FDN", "--agents", agents, "--rooms", str(n), "--seed", str(seed),
                        "--threads", str(threads), "--out", str(f)], env=env, check=True)
        print(f"{f.name}: rooms {done()}/{rooms}", flush=True)


def winners(f, rooms=None):
    out = {}
    for line in open(f):
        r = json.loads(line)
        if rooms is None or r["seed"] in rooms:
            out[r["seed"]] = [(g["seats"], g.get("winner"), g["turns"]) for m in r["matches"] for g in m["games"]]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("name")
    ap.add_argument("agent")
    ap.add_argument("--rooms", type=int, default=1000)
    ap.add_argument("--seed", type=int, default=9500)
    ap.add_argument("--threads", type=int, default=6)
    ap.add_argument("--out", type=Path, default=D / "bridge/forensics")
    ap.add_argument("--bin", type=Path, default=D / "heur-lab/bin/mtg8")
    ap.add_argument("--check", type=Path)
    ap.add_argument("--check-agent")
    a = ap.parse_args()
    out = a.out if a.out.is_absolute() else REPO / a.out
    out.mkdir(parents=True, exist_ok=True)
    fill = lambda s: s.replace("{repo}", str(REPO))
    env = dict(os.environ, MTG_FORMAT="set:FDN", MTG_HUMAN_DECKS=str(D / "runs/bridge/decks/current.jsonl"),
               MTG_DECK_MODEL=str(D / "bridge/s-current.json"))
    if a.check:
        ref = a.check if a.check.is_absolute() else REPO / a.check
        f = out / f"check-{ref.stem}.jsonl"
        rooms_run(a.bin, f"{fill(a.check_agent)}*1,heuristic*7", f, 24, a.seed, a.threads, env)
        mine = winners(f)
        theirs = winners(ref, set(mine))
        same = sum(mine[s] == theirs.get(s) for s in mine)
        print(f"check against {ref.name}: {same}/{len(mine)} rooms identical (every winner and game length)", flush=True)
        (out / f"check-{ref.stem}.json").write_text(json.dumps({"rooms": len(mine), "identical": same}))
    f = out / f"{a.name}.jsonl"
    rooms_run(a.bin, f"{fill(a.agent)}*1,heuristic*7", f, a.rooms, a.seed, a.threads, env)
    res = room_wr(f)
    (out / f"{a.name}.json").write_text(json.dumps(res))
    print(json.dumps(res))


if __name__ == "__main__":
    main()
