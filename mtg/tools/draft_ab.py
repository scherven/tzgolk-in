#!/usr/bin/env python3
"""Draft A/B summary: per analysed iteration, held-out human-pick agreement,
pick order vs 17Lands (Spearman of ATA), colour mix vs 17Lands decks; and
the shape of the decks each run's reward built (from replayed game logs) vs
human decks. usage: draft_ab.py OUT_JSON RUN..."""
import json, os, subprocess, sys
from collections import Counter
from pathlib import Path
import numpy as np

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""; H = REPO / "mtg/data.nosync/human"
out = Path(sys.argv[1]); runs = [Path(r) for r in sys.argv[2:]]
ref = json.loads((H / "fdn-17l-reference.json").read_text())
cards = json.loads((H / "fdn-cards.json").read_text())
ref_cards = ref["cards"] if isinstance(ref["cards"], dict) else json.loads(ref["cards"])
ref_colors = ref["colors"] if isinstance(ref["colors"], dict) else json.loads(ref["colors"].replace("'", '"'))
if isinstance(ref_cards, str):
    ref_cards = json.loads(ref_cards.replace("'", '"').replace("False", "false").replace("True", "true"))


def spearman(a, b):
    ra, rb = np.argsort(np.argsort(a)), np.argsort(np.argsort(b))
    return float(np.corrcoef(ra, rb)[0, 1])


def shape(deck):
    spells = [c for c in deck if c in cards and not cards[c]["land"]]
    lands = [c for c in deck if c in cards and cards[c]["land"]]
    return {"spells": len(spells), "creatures": sum(cards[c]["creature"] for c in spells),
            "cheap": sum(cards[c]["mv"] <= 2 for c in spells), "expensive": sum(cards[c]["mv"] >= 5 for c in spells),
            "lands_listed": len(lands), "basics_listed": sum(cards[c]["basic"] for c in lands)}


def summarise(rows):
    keys = rows[0].keys()
    return {k: {"mean": round(float(np.mean([r[k] for r in rows])), 2),
                "p10": float(np.percentile([r[k] for r in rows], 10)), "p90": float(np.percentile([r[k] for r in rows], 90))}
            for k in keys}


res = {}
# Human decks (sample) for the shape comparison.
hum = []
with open(H / "fdn-decks.jsonl", encoding="utf-8") as f:
    for i, line in enumerate(f):
        if i % 50 == 0:
            hum.append(shape(json.loads(line)["deck"]))
        if len(hum) >= 3000:
            break
res["human_decks"] = summarise(hum)
_m = json.loads((H / "fdn-deck-model.json").read_text())
res["support"] = _m.get("model", _m).get("support")

env = dict(os.environ, MTG_FORMAT="set:FDN", MTG_HUMAN_DECKS=str(H / "fdn-decks.jsonl"), MTG_HUMAN_POOLS=str(H / "fdn-pools.jsonl"))
for rd in runs:
    r = {"humanpick": {}, "games": {}}
    for p in sorted((rd / "analysis/humanpick").glob("i*.json")):
        j = json.loads(p.read_text())
        if "all" not in j:
            r.setdefault("humanpick_skipped", []).append({p.stem: str(j)[:200]})
            continue
        r["humanpick"][j["iter"]] = {"top1": j["all"]["top1"], "nll": j["all"]["nll"], "pick2-5": j["pick2-5"]["top1"]}
    for p in sorted((rd / "analysis/games").glob("i*.json")):
        j = json.loads(p.read_text())
        common = [c for c, v in j["cards"].items() if v["n"] >= 20 and c in ref_cards and not cards.get(c, {}).get("basic")]
        rho = spearman([j["cards"][c]["ata"] for c in common], [ref_cards[c]["ata"] for c in common]) if len(common) > 20 else None
        cols = j["colors"]
        tvd = 0.5 * sum(abs(cols.get(k, 0) - ref_colors.get(k, {}).get("deck_share", 0)) for k in set(cols) | set(ref_colors))
        r["games"][j["iter"]] = {"ata_rho": rho, "cards": len(common), "color_tvd": round(tvd, 3),
                                 "mono_or_3+": round(sum(v for k, v in cols.items() if len(k) != 2), 3)}
    # Deck shape from the last two iterations' logs (the run's own reward builder).
    env["MTG_DECK_MODEL"] = json.loads((rd / "env.json").read_text())["MTG_DECK_MODEL"].replace("{repo}", str(REPO))
    logs = sorted((rd / "games").glob("i*.bin.zst"))[-2:]
    decks = []
    for lg in logs:
        p = subprocess.run([str(rd / f"bin/mtg-draft{EXE}"), "stats", "--log", str(lg)], capture_output=True, text=True, env=env)
        for line in p.stdout.splitlines()[:60]:
            for seat in json.loads(line)["game"]["seats"]:
                decks.append(shape(seat["deck"]))
    sup = res["support"]
    r["reward_decks"] = summarise(decks)
    r["reward_decks_in_support"] = round(float(np.mean([all(sup[k][0] <= d[k] <= sup[k][1] for k in ("creatures", "cheap", "expensive"))
                                                        for d in decks])), 3)
    r["human_decks_in_support"] = round(float(np.mean([all(sup[k][0] <= d[k] <= sup[k][1] for k in ("creatures", "cheap", "expensive"))
                                                       for d in hum])), 3)
    r["n_decks"] = len(decks)
    res[rd.name] = r
out.write_text(json.dumps(res, indent=1))
print(json.dumps(res, indent=1))
