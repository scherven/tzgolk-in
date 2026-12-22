#!/usr/bin/env python3.12
"""The night of 2026-12-21 as one trainctl job, `night`: one step at a time, 14 threads.

  night_queue.py    (writes mtg/data.nosync/runs/night and runs/draft-L; steps with a result are left alone)

Order: the rest of the scorer's four-arm games and the forensics arenas (moved here from the lab-cpu queue), the two
drafters of this record with their decks and games, play-steps to its end with its verdict games, then the search arenas.
A more urgent step goes in front: a JSON file with a lower number in runs/night/queue/cpu (format: mtg/tools/lab_queue.py).
"""
import json
import shutil
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
RUNS = REPO / "mtg/data.nosync/runs"
LAB = REPO / "mtg/data.nosync/lab"
NIGHT = RUNS / "night"
HERE = "experiments/2026-12-21-mtg-draft-free-labels/code/draft_ab.py"
AB = "{repo}/mtg/data.nosync/lab/bridge2-scorer/draft-ab"


def write(name, cmd):
    f = NIGHT / f"queue/cpu/{name}.json"
    if not f.with_suffix(".done").exists():
        f.write_text(json.dumps({"name": name.split("-", 1)[1], "cmd": cmd, "env": {}, "timeout": 0}, indent=1))


def twin():
    """draft-L: draft-F with the other reward. The trainer starts it from its config."""
    f, l = RUNS / "draft-F", RUNS / "draft-L"
    if (l / "config.json").exists():
        return
    (l / "bin").mkdir(parents=True)
    shutil.copy2(f / "bin/mtg-draft", l / "bin/mtg-draft")
    cfg = json.loads((f / "config.json").read_text())
    cfg.update(run=str(l), bin=str(l / "bin/mtg-draft"))
    cfg.pop("changes", None)
    (l / "config.json").write_text(json.dumps(cfg, indent=1) + "\n")
    env = json.loads((f / "env.json").read_text())
    env["MTG_DECK_MODEL"] = "{repo}/mtg/data.nosync/bridge/s-current.json"
    (l / "env.json").write_text(json.dumps(env, indent=1))
    (l / "OWNER").write_text((f / "OWNER").read_text())


def main():
    (NIGHT / "queue/cpu").mkdir(parents=True, exist_ok=True)
    (NIGHT / "config.json").write_text(json.dumps({"kind": "job", "cmd": [
        "{py}", "mtg/tools/lab_queue.py", "--lane", "cpu", "--dir", "{run}/queue", "--job", "{run}", "--threads", "{threads}"]}))
    (NIGHT / "env.json").write_text(json.dumps({"MTG_PHASE": "{repo}/mtg/data.nosync/lab/phase-data-1216"}))
    (NIGHT / "OWNER").write_text((RUNS / "lab-cpu/OWNER").read_text())
    for old in sorted((LAB / "queue/cpu").glob("02[0-2]-*.json")):
        if not old.with_suffix(".done").exists():
            old.rename(NIGHT / "queue/cpu" / old.name)
    twin()
    step = lambda run: ["{py}", "mtg/tools/run_step.py", f"mtg/data.nosync/runs/{run}", "--threads", "{threads}"]
    write("030-draft-F", step("draft-F"))
    write("031-draft-L", step("draft-L"))
    last = "{repo}/mtg/data.nosync/runs/draft-%s/nets/i00150.safetensors"
    write("032-draft-decks", ["{py}", HERE, "decks", "--dir", AB, "--f", last % "F", "--l", last % "L", "--threads", "{threads}"])
    write("033-draft-games", ["{py}", HERE, "games", "--dir", AB, "--games", "40000", "--threads", "{threads}"])
    write("034-draft-rates", ["{py}", HERE, "rates", "--dir", AB])
    write("100-play-steps", step("play-steps"))
    write("110-play-steps-verdict", ["{py}", "experiments/2026-12-21-mtg-play-steps/code/verdict.py", "--threads", "{threads}"])
    write("200-search-arenas", ["{py}", "mtg/tools/lab_queue.py", "--lane", "cpu", "--dir", "{repo}/mtg/data.nosync/runs/search-arenas/queue",
                                "--job", "{repo}/mtg/data.nosync/runs/search-arenas", "--threads", "{threads}"])
    print("\n".join(p.stem for p in sorted((NIGHT / "queue/cpu").glob("*.json"))))


if __name__ == "__main__":
    main()
