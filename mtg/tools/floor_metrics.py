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
- cancelled casts;
- open decisions per game (two or more options, less the ones the floor
  played itself: `floor:` notes), for the floor agents;
- open-board lethal, checked from the board and not by the floor's own code:
  at a declaration of attackers the defender has no untapped creature and
  the valid attackers' power reaches its life; converted when the attacker
  wins on that turn (a fog, lifegain or removal at instant speed can stop
  it, so a few misses are not the attacker's fault);
- cast rate by card type: of the nonland cards a player drew (or started
  with), the share it cast; and the cards it most often drew and never cast;
- casts per game by card type, and notes by the type of the card chosen
  (instant, sorcery, enchantment, artifact, creature, planeswalker,
  ability, land, combat, other).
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
        info[k] = ("Land" in c["card_type"]["core_types"], mv, c["card_type"]["core_types"])
    return info


TYPE_ORDER = ["Planeswalker", "Instant", "Sorcery", "Enchantment", "Artifact", "Creature", "Battle", "Land"]


def cast_name(option):
    """The card a "CastSpell: NAME, NAME, type=..." option casts. Names can
    hold commas ("Krenko, Mob Boss"), so the repeated name is split in half."""
    if not option.startswith("CastSpell: "):
        return None
    body = re.sub(r", type=.*$", "", option[len("CastSpell: "):])
    half = (len(body) - 2) // 2
    if len(body) >= 3 and body[half:half + 2] == ", " and body[:half] == body[half + 2:]:
        return body[:half]
    return body.split(",")[0].strip()


def kind_of(option, info):
    """The kind of card or action a traced option string names."""
    if option.startswith(("DeclareAttackers", "DeclareBlockers")):
        return "combat"
    if option.startswith("ActivateAbility"):
        return "ability"
    if option.startswith("PlayLand"):
        return "land"
    name = cast_name(option)
    if name:
        types = info.get(name.lower(), (0, 0, []))[2]
        for t in TYPE_ORDER:
            if t in types:
                return t.lower()
    return "other"


def cast_rates(drawn, cast, info):
    by = collections.defaultdict(lambda: [0, 0])
    for n, k in drawn.items():
        types = info.get(n.lower(), (0, 0, []))[2]
        t = next((t.lower() for t in TYPE_ORDER if t in types), "other")
        by[t][0] += k
        by[t][1] += cast[n]
    return {t: [d, round(c / d, 3) if d else None] for t, (d, c) in sorted(by.items())}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--json", default=None)
    a = ap.parse_args()
    info = card_info()
    is_land = lambda n: info.get(n.lower(), (False, 0, []))[0]
    mv = lambda n: info.get(n.lower(), (False, 99, []))[1]
    casts = collections.defaultdict(collections.Counter)
    card_drawn = collections.defaultdict(collections.Counter)
    card_cast = collections.defaultdict(collections.Counter)
    notes_by_kind = collections.defaultdict(collections.Counter)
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
                    cast_now = [collections.Counter(), collections.Counter()]
                    for d in g["decisions"]:
                        t = d.get("t")
                        if t and isinstance(d["c"], int) and d["c"] < len(t["options"]):
                            name = cast_name(t["options"][d["c"]])
                            if name:
                                cast_now[d["p"]][name] += 1
                    for p in (0, 1):
                        ag = seat_agent[p]
                        drawn = collections.Counter(n for n in g.get("drawn", [[], []])[p] if not is_land(n))
                        card_drawn[ag].update(drawn)
                        # A card counts as cast once per copy drawn at most
                        # (a cast that was then cancelled shows up too).
                        card_cast[ag].update({n: min(k, drawn[n]) for n, k in cast_now[p].items() if n in drawn})
                    for d in g["decisions"]:
                        ag = seat_agent[d["p"]]
                        A[ag]["decisions"] += 1
                        if d.get("n", 0) >= 2:
                            A[ag]["choices"] += 1
                        t = d.get("t")
                        chosen = ""
                        if t and isinstance(d["c"], int) and d["c"] < len(t["options"]):
                            chosen = t["options"][d["c"]]
                        if chosen.startswith("CastSpell"):
                            casts[ag][kind_of(chosen, info)] += 1
                        if d.get("a"):
                            notes[ag][d["a"]] += 1
                            if d["a"].startswith("floor:") and d.get("n", 0) >= 2:
                                A[ag]["forced"] += 1
                            if d["a"].startswith("open:"):
                                A[ag]["open_notes"] += 1
                            elif not d["a"].startswith("floor:"):
                                notes_by_kind[ag][(d["a"], kind_of(chosen, info) if chosen else "other")] += 1
                        if t:
                            by_turn[t["turn"]].append(d)
                            c = d["c"]
                            if isinstance(c, int) and c < len(t["options"]) and t["options"][c].startswith("CancelCast"):
                                A[ag]["cancels"] += 1
                    for turn, ds in by_turn.items():
                        for d in ds:
                            t = d["t"]
                            w = t["waiting"]
                            if not w.startswith("DeclareAttackers"):
                                continue
                            act = t["active"]
                            m = re.search(r"valid_attacker_ids: \[([^\]]*)\]", w)
                            if not m:
                                break
                            ids = {int(x) for x in re.findall(r"ObjectId\((\d+)\)", m.group(1))}
                            power = sum(max(o["pt"][0], 0) for o in t["battlefield"] if o["id"] in ids and o.get("pt"))
                            blockers = [o for o in t["battlefield"] if o["controller"] != act and o.get("pt") and not o["tapped"]]
                            life = t["players"][1 - act]["life"]
                            if not blockers and power >= life > 0:
                                ag = seat_agent[act]
                                A[ag]["lethal_chances"] += 1
                                if not (g.get("winner") == g["seats"][act] and max(by_turn) == turn):
                                    A[ag]["lethal_missed"] += 1
                            break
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
        n = collections.Counter({k: v for k, v in n.items() if not k.startswith("open:")})
        broke = {k[6:]: v for k, v in n.items() if k.startswith("broke:")}
        out[ag] = {
            "games": c["games"],
            "score": round(c["score"] / g, 3),
            "turns_per_game": round(c["turns"] / g, 1),
            "choices_per_game": round(c["choices"] / g, 1),
            "floor_played_per_game": round(c["forced"] / g, 1),
            "open_per_game": round((c["choices"] - c["forced"]) / g, 1),
            "open_noted_per_game": round(c["open_notes"] / g, 1),
            "land_missed_pct": round(100 * c["land_missed"] / max(c["land_chances"], 1), 1),
            "mana_unused_pct_of_turns": round(100 * c["mana_unused"] / max(c["own_turns"], 1), 1),
            "cancels_per_game": round(c["cancels"] / g, 2),
            "open_board_lethal": [c["lethal_chances"], c["lethal_missed"]],
            "missed_per_100_games": {k: round(100 * v / g, 1) for k, v in sorted(missed.items())},
            "broke_per_100_games": {k: round(100 * v / g, 1) for k, v in sorted(broke.items())},
            "casts_per_game": {k: round(v / g, 2) for k, v in sorted(casts[ag].items())},
            "cast_rate_by_type": cast_rates(card_drawn[ag], card_cast[ag], info),
            "never_cast": [(n, k) for n, k in card_drawn[ag].most_common() if card_cast[ag][n] == 0 and k >= 20][:12],
            "notes_by_kind_per_100": {f"{a} {k}": round(100 * v / g, 1) for (a, k), v in sorted(notes_by_kind[ag].items())},
        }
    text = json.dumps(out, indent=1)
    print(text)
    if a.json:
        Path(a.json).write_text(text)


if __name__ == "__main__":
    main()
