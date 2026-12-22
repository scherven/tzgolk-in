"""Per-agent play metrics from traced room event files (`room games --trace`,
`room run --trace`, puzzles), for the rules floor (experiments/2026-12-22-mtg-rules-floor).

    python mtg/tools/floor_metrics.py FILE.jsonl [FILE...] [--json OUT]

Per agent (the event's agent label of the seat):
- games, score (wins + half draws), mean turns;
- land drops: own turns where it held a land during its main phase and the
  turn ended with no more lands on its battlefield than it started with;
- unused mana: own turns ending with at least as many untapped lands as the
  cheapest nonland card in its hand costs, and nothing cast that turn
  (colours ignored, so this overcounts a little);
- auditor notes (`Decision.a`, mtg_ai::floor::audit): `missed:REASON` (the
  floor would have played something else: a lethal attack, a land, a spell
  that wins), `broke:REASON` (a choice the floor strikes: does_nothing,
  harmful, cancel, swing_back, survive, unused_mana, idle_step), per 100 games;
- cancelled casts.
"""
import argparse
import collections
import json
import os
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CARDS = REPO / "mtg" / "phase.nosync" / "client" / "public" / "card-data.json"


def card_info():
    cd = json.loads(CARDS.read_text(encoding="utf-8"))
    info = {}
    for k, c in cd.items():
        m = c.get("mana_cost")
        mv = 0
        if isinstance(m, dict) and m.get("type") == "Cost":
            mv = (m.get("generic") or 0) + len(m.get("shards") or [])
        info[k] = ("Land" in c["card_type"]["core_types"], mv)
    return info


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--json", default=None)
    a = ap.parse_args()
    info = card_info()
    is_land = lambda n: info.get(n.lower(), (False, 0))[0]
    mv = lambda n: info.get(n.lower(), (False, 99))[1]
    A = collections.defaultdict(lambda: collections.Counter())
    notes = collections.defaultdict(collections.Counter)
    for f in a.files:
        for line in open(f, encoding="utf-8"):
            ev = json.loads(line)
            agents = ev["agents"]
            for m in ev.get("matches", []):
                for g in m["games"]:
                    seat_agent = [agents[s].split(" | ")[0] for s in g["seats"]]
                    for p in (0, 1):
                        ag = seat_agent[p]
                        A[ag]["games"] += 1
                        A[ag]["turns"] += g.get("turns", 0)
                        if g.get("winner") is None:
                            A[ag]["score"] += 0.5
                        elif g["winner"] == g["seats"][p]:
                            A[ag]["score"] += 1
                    by_turn = collections.defaultdict(list)
                    for d in g["decisions"]:
                        ag = seat_agent[d["p"]]
                        A[ag]["decisions"] += 1
                        if d.get("n", 0) >= 2:
                            A[ag]["choices"] += 1
                        if d.get("a"):
                            notes[ag][d["a"]] += 1
                        t = d.get("t")
                        if t:
                            by_turn[t["turn"]].append(d)
                            c = d["c"]
                            if isinstance(c, int) and c < len(t["options"]) and t["options"][c].startswith("CancelCast"):
                                A[ag]["cancels"] += 1
                    turns = sorted(by_turn)
                    for turn in turns[:-1]:  # the last turn may be cut short
                        ds = by_turn[turn]
                        act = ds[0]["t"]["active"]
                        ag = seat_agent[act]
                        lands = lambda t: sum(1 for o in t["battlefield"] if o["controller"] == act and is_land(o["name"]))
                        first, last = ds[0]["t"], ds[-1]["t"]
                        main_hand = [d["t"]["players"][act]["hand"] for d in ds if "Main" in d["t"]["phase"]]
                        had_land = any(any(is_land(n) for n in h) for h in main_hand)
                        A[ag]["own_turns"] += 1
                        if had_land:
                            A[ag]["land_chances"] += 1
                            if lands(last) <= lands(first):
                                A[ag]["land_missed"] += 1
                        untapped = sum(1 for o in last["battlefield"] if o["controller"] == act and is_land(o["name"]) and not o["tapped"])
                        hand = last["players"][act]["hand"]
                        spells = [mv(n) for n in hand if not is_land(n)]
                        hand0 = first["players"][act]["hand"]
                        cast_any = any(not is_land(n) for n in hand0 if hand0.count(n) > hand.count(n))
                        if spells and untapped >= min(spells) and not cast_any:
                            A[ag]["mana_unused"] += 1
    out = {}
    for ag, c in sorted(A.items()):
        g = max(c["games"], 1)
        n = notes[ag]
        missed = {k[7:]: v for k, v in n.items() if k.startswith("missed:")}
        broke = {k[6:]: v for k, v in n.items() if k.startswith("broke:")}
        out[ag] = {
            "games": c["games"],
            "score": round(c["score"] / g, 3),
            "turns_per_game": round(c["turns"] / g, 1),
            "choices_per_game": round(c["choices"] / g, 1),
            "land_missed_pct": round(100 * c["land_missed"] / max(c["land_chances"], 1), 1),
            "mana_unused_pct_of_turns": round(100 * c["mana_unused"] / max(c["own_turns"], 1), 1),
            "cancels_per_game": round(c["cancels"] / g, 2),
            "missed_per_100_games": {k: round(100 * v / g, 1) for k, v in sorted(missed.items())},
            "broke_per_100_games": {k: round(100 * v / g, 1) for k, v in sorted(broke.items())},
        }
    text = json.dumps(out, indent=1)
    print(text)
    if a.json:
        Path(a.json).write_text(text)


if __name__ == "__main__":
    main()
