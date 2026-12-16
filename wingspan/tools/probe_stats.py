#!/usr/bin/env python3
"""Values from paired probes (target-plan/release/probe output).

    python3 tools/probe_stats.py report --files P1.jsonl ... --out NAME

For every probe the probed seat's margin (its score minus the mean of the
others) is computed in each arm; an arm's value is its margin minus the
baseline arm's in the same probe (the net's own choice; "none" for gifts),
averaged over probes, with 95% intervals over probes. Arms share the game
up to the probe point and the random stream after it, so the difference is
the effect of the probed change under this net's play.

Tables per kind: value by round; how often the net picks each arm; for
action and habitat also by the length of the row the action uses or the bird
goes into ("when does upgrading a row pay"); for gift the exchange rate of
each resource in points by round. Writes data/birdrank/probes/NAME.json/.md.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "birdrank" / "probes"
ROW_OF = {"food": 0, "eggs": 1, "cards": 2, "forest": 0, "grassland": 1, "wetland": 2}


def margin(sc, q):
    sc = np.asarray(sc, dtype=float)
    return float(sc[q] - (sc.sum() - sc[q]) / (len(sc) - 1))


def stat(v):
    v = np.asarray(v, dtype=float)
    if len(v) < 2:
        return None
    return {"value": round(float(v.mean()), 2), "ci95": round(float(1.96 * v.std(ddof=1) / math.sqrt(len(v))), 2), "n": int(len(v))}


def load(files):
    for f in files:
        import gzip
        with (gzip.open(f, "rt") if str(f).endswith(".gz") else open(f)) as fh:
            for line in fh:
                try:
                    yield json.loads(line)
                except json.JSONDecodeError:
                    continue


def analyse(probes):
    by_kind = defaultdict(list)
    for p in probes:
        by_kind[p["k"]].append(p)
    out = {}
    for kind, ps in by_kind.items():
        cells = defaultdict(list)       # (arm, round) -> diffs
        rowcells = defaultdict(list)    # (arm, row length) -> diffs
        framecells = defaultdict(list)  # (frame, arm) -> diffs
        picks = defaultdict(lambda: defaultdict(int))  # round -> arm -> count
        mass = defaultdict(lambda: defaultdict(float))
        regret = defaultdict(list)
        for p in ps:
            q, r = p["q"], p["r"]
            arms = p["a"]
            base_key = "none" if kind == "gift" else next(k for k in arms if k.startswith("net:"))
            base = margin(arms[base_key], q)
            chosen = base_key.split(":", 1)[-1]
            picks[r][chosen] += 1
            for k, v in p.get("p", {}).items():
                mass[r][k] += v
            vals = {}
            for k, sc in arms.items():
                if k == base_key or k.startswith("net:"):
                    continue
                d = margin(sc, q) - base
                vals[k] = d
                for rr in (r, "all"):
                    cells[(k, rr)].append(d)
                if k in ROW_OF and kind in ("action", "habitat"):
                    rowcells[(k, p["x"][ROW_OF[k]])].append(d)
                if p.get("f"):
                    framecells[(p["f"], k)].append(d)
            if kind != "gift" and vals:
                regret[r].append(max(vals.values()))  # best arm in this probe vs the net's pick (an upper bound: noisy max)
        arms = sorted({k for k, _ in cells})
        res = {"probes": len(ps), "arms": arms,
               "by_round": {a: {("all" if rr == "all" else f"r{rr + 1}"): stat(cells[(a, rr)]) for rr in (0, 1, 2, 3, "all") if cells[(a, rr)]} for a in arms}}
        if kind != "gift":
            res["net_picks"] = {f"r{r + 1}": {a: round(c / sum(picks[r].values()), 3) for a, c in sorted(picks[r].items())} for r in sorted(picks)}
            res["net_mass"] = {f"r{r + 1}": {a: round(v / sum(picks[r].values()), 3) for a, v in sorted(mass[r].items())} for r in sorted(mass)}
        if rowcells:
            res["by_row_length"] = {a: {str(L): stat(rowcells[(a, L)]) for L in range(6) if len(rowcells[(a, L)]) >= 30} for a in arms if a in ROW_OF}
        if framecells:
            res["by_frame"] = {f"{f} {a}": stat(v) for (f, a), v in sorted(framecells.items())}
        out[kind] = res
    return out


TITLES = {
    "action": ("Value of each action vs the net's own choice (points)", "a turn's action, forced; the net plays within it"),
    "habitat": ("Where to play a bird vs the net's own choice (points)", "birds with two or more legal habitats"),
    "draw": ("Card picks in the draw-cards action vs the net's choice", "deck = blind draw, tray = best tray card by the net, stop = end the action early"),
    "dice": ("Die picks in the gain-food action vs the net's choice", "reset = reroll the feeder (when allowed)"),
    "bonus": ("Row bonus conversions vs the net's choice", "yes = convert (bird for a die, food for an egg, egg for a card)"),
    "brown": ("Optional brown powers vs the net's choice", ""),
    "gift": ("Exchange rates: one more resource at the start of a turn (points)", "vs no gift"),
}


def cell(s):
    return "" if s is None else f"{s['value']:+.2f} ± {s['ci95']:.2f}"


def write_md(name, d):
    L = [f"# Probe values ({name})", "",
         "Each value is the probed seat's final margin in that arm minus the baseline arm's, in the same game "
         "from the same point with the same dice and draws afterwards. Negative = worse than the net's own choice.", ""]
    for kind, res in d.items():
        t, sub = TITLES.get(kind, (kind, ""))
        L += [f"## {t}", "", f"{res['probes']} probes. {sub}", "", "| arm | round 1 | round 2 | round 3 | round 4 | all |", "|---|---|---|---|---|---|"]
        for a in res["arms"]:
            br = res["by_round"][a]
            L.append(f"| {a} | " + " | ".join(cell(br.get(k)) for k in ("r1", "r2", "r3", "r4", "all")) + " |")
        if "net_picks" in res:
            L += ["", "How often the net picks each arm:", "", "| round | " + " | ".join(res["arms"]) + " |", "|---|" + "---|" * len(res["arms"])]
            for r, v in res["net_picks"].items():
                L.append(f"| {r} | " + " | ".join(f"{v.get(a, 0):.2f}" for a in res["arms"]) + " |")
        if res.get("by_row_length"):
            L += ["", "By the length of the row the arm uses (birds already in it):", "", "| arm | " + " | ".join(f"{i} birds" for i in range(6)) + " |", "|---|" + "---|" * 6]
            for a, v in res["by_row_length"].items():
                L.append(f"| {a} | " + " | ".join(cell(v.get(str(i))) for i in range(6)) + " |")
        if res.get("by_frame"):
            L += ["", "| conversion | value |", "|---|---|"] + [f"| {k} | {cell(v)} |" for k, v in res["by_frame"].items()]
        L.append("")
    (OUT / f"{name}.md").write_text("\n".join(L) + "\n")


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("report")
    r.add_argument("--files", nargs="+", required=True); r.add_argument("--out", required=True)
    a = ap.parse_args()
    d = analyse(load(a.files))
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{a.out}.json").write_text(json.dumps(d, indent=1))
    write_md(a.out, d)
    print(f"-> {OUT / a.out}.json, .md")
    return 0


if __name__ == "__main__":
    sys.exit(main())
