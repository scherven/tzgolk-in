#!/usr/bin/env python3.12
"""Writes the trainctl job `search-arenas`: every arm of this record in pieces of 100 deals, as a queue in the job's own
folder with relative paths, so that it runs on the Mac or the PC (`trainctl.py switch search-arenas pc`).
Pieces are ordered so that after each round all arms have played the same deals. The card data (of 2026-12-16) comes
along too: the Mac's own copy is about to be made anew for a newer engine."""
import json, shutil, sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
RUN = REPO / "mtg/data.nosync/runs/search-arenas"
C08 = REPO / "mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors"
SEARCH = "search:{run}/nets/c08.safetensors@sims=16,k=4,ahead=4,same=1,cs=1,pick=visited"
NET, PHASE, GUESS = "net:{run}/nets/c08.safetensors", "bot:phase", {"MTG_GUESS_DECKS": "300"}
ARMS = [  # name, a, b, environment
    ("a4", SEARCH, NET, {}),
    ("a4guess", SEARCH, NET, GUESS),
    ("phase-c08", NET, PHASE, {}),
    ("phase-a4guess", SEARCH, PHASE, GUESS),
    ("a4all", SEARCH + ",all=1", NET, {}),
    ("a4allguess", SEARCH + ",all=1", NET, GUESS),
]

(RUN / "queue/cpu").mkdir(parents=True, exist_ok=True)
(RUN / "nets").mkdir(exist_ok=True)
(RUN / "out").mkdir(exist_ok=True)
CARDS = RUN / "phase/client/public"
CARDS.mkdir(parents=True, exist_ok=True)
for f in ("card-data.json", "coverage-data.json"):
    if not (CARDS / f).exists():
        shutil.copy2(REPO / "mtg/data.nosync/lab/perfws/phase-data/client/public" / f, CARDS / f)
if not (RUN / "nets/c08.safetensors").exists():
    shutil.copy2(C08, RUN / "nets/c08.safetensors")
(RUN / "config.json").write_text(json.dumps({"kind": "job", "cmd": [
    "{py}", "mtg/tools/lab_queue.py", "--lane", "cpu", "--dir", "{run}/queue", "--job", "{run}", "--threads", "{threads}"]}))
(RUN / "env.json").write_text(json.dumps({"MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": "{repo}/mtg/data.nosync/runs/bridge/decks/current.jsonl"}))
for piece in range(4):
    for i, (name, a, b, env) in enumerate(ARMS):
        step = {"name": f"{name}-{piece + 1}", "env": {**env, "MTG_PHASE": "{run}/phase"}, "timeout": 0, "cmd": [
            "{bin:mtg-play}", "arena", "--a", a, "--b", b, "--deals", "100", "--players", "2", "--threads", "{threads}",
            "--seed", str(9300 + piece), "--quiet", "--resume", "--results", f"{{run}}/out/{name}-{piece + 1}.jsonl"]}
        f = RUN / f"queue/cpu/{piece + 1}{i}0-{name}-{piece + 1}.json"
        if not f.with_suffix(".done").exists():
            f.write_text(json.dumps(step, indent=1))
print(len(list((RUN / "queue/cpu").glob("*.json"))), "steps in", RUN)
