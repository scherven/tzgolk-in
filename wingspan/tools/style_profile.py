#!/usr/bin/env python3
"""Play-style profile of an `xarena --shadow` run: how our agent and their net
play (action mix per round, upgrade rates, brown powers, setup, birds), and how
far apart the two styles are.

    python3 tools/style_profile.py GAMES.jsonl [--out STYLE.json]
    python3 tools/style_profile.py A.jsonl B.jsonl ...   (table side by side)

GAMES.jsonl is xarena's game file; its shadow log GAMES.shadow.jsonl sits next
to it. `distance` is the L1 distance over the action-mix and upgrade rates
(their net against itself across two 200-game samples: about 0.15; our nets
against theirs: about 2); `bird_cosine` compares how often each bird ends on
the board (their net against itself: about 0.96; ours against theirs: about 0.7).
"""
from __future__ import annotations

import collections as C
import json
import math
import re
import sys
from pathlib import Path

PTS = ("birds", "bonus", "goals", "eggs", "cached", "tucked")
RATE_KEYS = [f"r{r}_{k}" for r in range(1, 5) for k in ("bird", "food", "eggs", "cards")] + \
    ["up_forest", "up_grass", "up_wet", "brown_yes"]


def _step(x: dict) -> str:
    return x["step"] if x["side"] == "ours" else x["theirs"]


def _cat(s: str) -> str:
    return {"Action(1)": "food", "Action(2)": "eggs", "Action(3)": "cards"}.get(s, "bird")


def side_profile(games: list, sh: list, side: str) -> tuple[dict, dict]:
    n = max(1, len(games))
    p: dict = {}
    bd = C.Counter(); birds = C.Counter(); hab = C.Counter(); nb = 0
    for g in games:
        o = g["our_seat"]
        i = o if side == "ours" else 1 - o
        for k, v in re.findall(r"(\w+): (-?\d+)", g["breakdown"][i]):
            bd[k] += int(v)
        bs = (g.get("boards") or [{}, {}])[i].get("birds", [])
        nb += len(bs)
        for b in bs:
            birds[b["bird"]] += 1
            hab[b["hab"]] += 1
    for k in PTS:
        p[f"pts_{k}"] = bd[k] / n
    p["pts_total"] = sum(bd[k] for k in PTS) / n
    p["birds_on_board"] = nb / n
    for h in ("Forest", "Grassland", "Wetland"):
        p[f"hab_{h}"] = hab[h] / n
    xs = [x for x in sh if x["side"] == side]
    ca = [x for x in xs if x["frame"] == "ChooseAction"]
    for rd in range(4):
        ys = [x for x in ca if x["round"] == rd]
        c = C.Counter(_cat(_step(x)) for x in ys)
        for k in ("bird", "food", "eggs", "cards"):
            p[f"r{rd + 1}_{k}"] = c[k] / max(1, len(ys))
    for f, lab in (("FoodBonus", "up_forest"), ("EggBonus", "up_grass"), ("CardBonus", "up_wet")):
        ys = [x for x in xs if x["frame"] == f]
        p[lab] = sum(_step(x) != "Stop" for x in ys) / max(1, len(ys))
    ys = [x for x in xs if x["frame"] == "OfferBrown"]
    used = sum(_step(x) not in ("Stop", "No") for x in ys)
    p["brown_yes"] = used / max(1, len(ys))
    p["brown_used_pg"] = used / n
    sd = [x for x in xs if x["frame"] == "SetupDiscardBird" and _step(x) != "Stop"]
    p["setup_birds_kept"] = 5 - len(sd) / n
    if side == "theirs":
        t = [x for x in xs if "agree" in x]
        p["agree_with_them"] = sum(bool(x["agree"]) for x in t) / max(1, len(t))
    return p, dict(birds)


def cosine(a: dict, b: dict) -> float:
    k = set(a) | set(b)
    num = sum(a.get(x, 0) * b.get(x, 0) for x in k)
    den = math.sqrt(sum(v * v for v in a.values()) * sum(v * v for v in b.values()))
    return num / den if den else float("nan")


def distance(a: dict, b: dict) -> float:
    return sum(abs(a[k] - b[k]) for k in RATE_KEYS)


def profile(games_path: Path) -> dict:
    games_path = Path(games_path)
    games = [json.loads(l) for l in games_path.read_text().splitlines() if l.strip()]
    shp = games_path.with_suffix(".shadow.jsonl")
    sh = [json.loads(l) for l in shp.read_text().splitlines() if l.strip()] if shp.exists() else []
    ours, ob = side_profile(games, sh, "ours")
    theirs, tb = side_profile(games, sh, "theirs")
    return {"games": len(games), "shadow_rows": len(sh), "ours": ours, "theirs": theirs,
            "distance": distance(ours, theirs), "bird_cosine": cosine(ob, tb),
            "birds_ours": ob, "birds_theirs": tb}


def main() -> None:
    args = sys.argv[1:]
    out = None
    if "--out" in args:
        i = args.index("--out")
        out = Path(args[i + 1])
        del args[i:i + 2]
    profs = [(Path(a).stem, profile(Path(a))) for a in args]
    if out is not None:
        out.write_text(json.dumps(profs[0][1], indent=1) + "\n")
    keys = list(profs[0][1]["ours"])
    print(f"{'':18s}" + "".join(f"{n[:14]:>15s}{'them':>9s}" for n, _ in profs))
    for k in keys:
        print(f"{k:18s}" + "".join(f"{p['ours'][k]:15.3f}{p['theirs'][k]:9.3f}" for _, p in profs))
    print(f"{'distance':18s}" + "".join(f"{p['distance']:15.2f}{'':9s}" for _, p in profs))
    print(f"{'bird_cosine':18s}" + "".join(f"{p['bird_cosine']:15.3f}{'':9s}" for _, p in profs))
    print(f"{'agree_with_them':18s}" + "".join(f"{p['theirs'].get('agree_with_them', float('nan')):15.3f}{'':9s}" for _, p in profs))


if __name__ == "__main__":
    main()
