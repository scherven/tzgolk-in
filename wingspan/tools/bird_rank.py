#!/usr/bin/env python3
"""Bird power rankings: what the AI thinks of each bird, 0-100.

    python3 tools/bird_rank.py --run v2a       # play (resumable) + rank, the run's best net
    python3 tools/bird_rank.py play --run v2-core --games 1000 --threads 3 [--sims 100]
    python3 tools/bird_rank.py rank --run v2a [--net-name gen0012]
    python3 tools/bird_rank.py list            # every rating made so far

Ratings are kept per training run, and so per card-set combination: games
are played with the run's own sets (config.json `sets`; --sets overrides).

`play` runs target/release/birdrank (build it with `cargo build --release
--bin birdrank`, or pass --bin) with the net's search in every seat, into
data/birdrank/RUN/NET/games.jsonl. It is resumable: rerun to add games;
Ctrl-C keeps every finished game. `rank` reads that log and writes
data/birdrank/RUN/NET/ranking.json, data/birdrank/RUN/latest.json,
data/birdrank/by-sets/SETS.json (the newest rating for that combination,
which the GUI shows for games with those sets) and data/birdrank/index.json.
Rerun both whenever a run accepts a better net.

The rating is absolute (averaged over every situation the bird came up in).
Each scale is a percentile among the birds with data (100 = best), after
shrinking each bird's raw number toward the average by a few pseudo-
observations, so a bird seen twice does not top a list on luck:

  play     when it could be played: the search's share of visits on it vs
           an even split over the options (x1 = no preference)
  value    when played, the search's expected outcome after playing it minus
           the position's value (utility points: 0.7 win + 0.3 score share)
  keep     share kept when dealt at setup
  draft    when in the tray at a draw: visit share vs an even split
  results  final utility of the seat that ended with it on its mat, minus
           an even share. Correlation, not cause: strong players end with
           more birds of every kind, and cheap birds come out with any hand.

overall  = weighted mean of the scale percentiles (play 30, value 25, keep 15,
           draft 15, results 15; missing scales are left out), re-ranked to
           0-100.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
OUT = DATA / "birdrank"
# counter indices (src/bin/birdrank.rs)
PLAY_N, PLAY_SHARE, PLAY_UNIF, PLAY_CHOSEN, PLAY_QADV, PLAY_QN = range(6)
TRAY_N, TRAY_SHARE, TRAY_UNIF, TRAY_TAKEN, DEALT, KEPT, ENDED, END_UTIL, END_MARGIN = range(6, 15)
WEIGHTS = {"play": 30, "value": 25, "keep": 15, "draft": 15, "results": 15}
LABELS = {
    "play": "Picked to play",
    "value": "Value of playing it",
    "keep": "Kept at setup",
    "draft": "Taken from the tray",
    "results": "Results when on a mat",
}


def run_sets(run: str) -> str:
    try:
        return json.loads((DATA / "runs" / run / "config.json").read_text()).get("sets", "all")
    except OSError:
        return "all"


def best_net(run: str) -> Path:
    st = json.loads((DATA / "runs" / run / "status.json").read_text())
    b = st.get("best")
    if not b or b == "rollout":
        sys.exit(f"bird_rank: run {run} has no best net yet")
    return DATA / "runs" / run / "nets" / f"{b}.safetensors"


def cmd_play(a) -> int:
    net = Path(a.net) if a.net else best_net(a.run)
    name = a.net_name or net.name.removesuffix(".safetensors")
    sets = a.sets or run_sets(a.run)
    d = OUT / a.run / name
    d.mkdir(parents=True, exist_ok=True)
    spec = f"mcts:{a.sims}:{net.resolve()},mix=0.5,greedy3=0,blas=1,fastdet=1"
    meta = {"run": a.run, "net": str(net.resolve()), "name": name, "agent": spec, "players": a.players, "sets": sets}
    (d / "meta.json").write_text(json.dumps(meta, indent=1))
    binp = a.bin or str(ROOT / "target" / "release" / "birdrank")
    cmd = ["nice", binp, "--agent", spec, "--games", str(a.games), "--threads", str(a.threads),
           "--players", str(a.players), "--sets", sets, "--seed", str(a.seed), "--out", str(d / "games.jsonl")]
    print("$", " ".join(cmd), flush=True)
    try:
        return subprocess.call(cmd)
    except KeyboardInterrupt:
        print("bird_rank: interrupted; finished games are kept, rerun to resume")
        return 130


def pct_ranks(vals: dict[int, float]) -> dict[int, int]:
    """Percentile (0-100, 100 = highest) of each value; ties share a rank."""
    items = sorted(vals.items(), key=lambda kv: kv[1])
    n = len(items)
    out = {}
    i = 0
    while i < n:
        j = i
        while j + 1 < n and items[j + 1][1] == items[i][1]:
            j += 1
        r = (i + j) / 2
        for k in range(i, j + 1):
            out[items[k][0]] = round(100 * r / (n - 1)) if n > 1 else 50
        i = j + 1
    return out


def cmd_rank(a) -> int:
    if a.net_name:
        name = a.net_name
    else:
        net = Path(a.net) if a.net else best_net(a.run)
        name = net.name.removesuffix(".safetensors")
    d = OUT / a.run / name
    games = d / "games.jsonl"
    if not games.exists():
        sys.exit(f"bird_rank: no {games}; run `play` first")
    tot: dict[int, list[float]] = {}
    n_games = 0
    players = 4
    for line in games.read_text().splitlines():
        try:
            g = json.loads(line)
        except ValueError:
            continue  # a torn last line
        n_games += 1
        players = g.get("players", players)
        for k, v in g["b"].items():
            t = tot.setdefault(int(k), [0.0] * 15)
            for i, x in enumerate(v):
                t[i] += x
    even = 1 / players
    # Raw numbers, shrunk toward the average.
    allv = list(tot.values())
    keep_rate = sum(t[KEPT] for t in allv) / max(1, sum(t[DEALT] for t in allv))
    raw: dict[str, dict[int, float]] = {k: {} for k in WEIGHTS}
    detail: dict[int, dict] = {}
    for c, t in tot.items():
        dd = {}
        if t[PLAY_N] > 0:
            r = (t[PLAY_SHARE] + 1.0) / (t[PLAY_UNIF] + 1.0)  # +1 "even-split" pseudo-observation
            raw["play"][c] = math.log(r)
            dd["play"] = {"raw": round(r, 2), "unit": "x even split", "n": int(t[PLAY_N]),
                          "chosen": int(t[PLAY_CHOSEN])}
        if t[PLAY_QN] > 0:
            v = t[PLAY_QADV] / (t[PLAY_QN] + 5)
            raw["value"][c] = v
            dd["value"] = {"raw": round(100 * v, 2), "unit": "utility pts vs position", "n": int(t[PLAY_QN])}
        if t[DEALT] > 0:
            k = (t[KEPT] + 5 * keep_rate) / (t[DEALT] + 5)
            raw["keep"][c] = k
            dd["keep"] = {"raw": round(100 * t[KEPT] / t[DEALT], 1), "unit": "% kept", "n": int(t[DEALT])}
        if t[TRAY_N] > 0:
            r = (t[TRAY_SHARE] + 1.0) / (t[TRAY_UNIF] + 1.0)
            raw["draft"][c] = math.log(r)
            dd["draft"] = {"raw": round(r, 2), "unit": "x even split", "n": int(t[TRAY_N]),
                           "taken": int(t[TRAY_TAKEN])}
        if t[ENDED] > 0:
            u = (t[END_UTIL] - even * t[ENDED]) / (t[ENDED] + 10)
            raw["results"][c] = u
            dd["results"] = {"raw": round(100 * (t[END_UTIL] / t[ENDED] - even), 1), "unit": "utility pts vs even",
                             "n": int(t[ENDED]), "margin": round(t[END_MARGIN] / t[ENDED], 1)}
        detail[c] = dd
    pct = {k: pct_ranks(v) for k, v in raw.items()}
    combo = {}
    for c in tot:
        w = sum(WEIGHTS[k] for k in WEIGHTS if c in pct[k])
        if w:
            combo[c] = sum(WEIGHTS[k] * pct[k][c] for k in WEIGHTS if c in pct[k]) / w
    overall = pct_ranks(combo)
    birds = {}
    for c in combo:
        sc = {k: {**detail[c][k], "score": pct[k][c]} for k in WEIGHTS if c in pct[k]}
        n_obs = sum(v.get("n", 0) for v in sc.values())
        birds[str(c)] = {"overall": overall[c], "scales": sc, "observations": n_obs,
                         "low_data": n_obs < 15}
    meta = json.loads((d / "meta.json").read_text()) if (d / "meta.json").exists() else {}
    sets = meta.get("sets") or run_sets(a.run)
    doc = {"run": a.run, "sets": sets, "net": name, "agent": meta.get("agent"), "games": n_games, "players": players,
           "made": time.strftime("%Y-%m-%d %H:%M"), "labels": LABELS, "weights": WEIGHTS,
           "note": "Absolute rating: percentile among the birds with data, over every situation in the games. "
                   "Results is correlation, not cause.",
           "birds": birds}
    put(d / "ranking.json", doc)
    put(OUT / a.run / "latest.json", doc)
    put(OUT / "by-sets" / f"{sets}.json", doc)
    write_index()
    top = sorted(birds.items(), key=lambda kv: -kv[1]["overall"])
    print(f"bird_rank: {len(birds)} birds rated from {n_games} games of {a.run}/{name} ({sets}) -> {OUT / 'by-sets' / (sets + '.json')}")
    try:
        names = {b["id"]: b["name"] for b in json.loads(subprocess.run(
            ["curl", "-s", "127.0.0.1:8792/api/cards"], capture_output=True, text=True, timeout=5).stdout)["birds"]}
    except Exception:
        names = {}
    for c, v in top[:10]:
        print(f"  {v['overall']:3d}  {names.get(int(c), c)}")
    return 0


def put(p: Path, doc: dict) -> None:
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(doc))
    os.replace(tmp, p)


def write_index() -> list[dict]:
    """data/birdrank/index.json: one row per rating made (run, net, sets, games)."""
    rows = []
    for r in sorted(OUT.glob("*/*/ranking.json")):
        try:
            doc = json.loads(r.read_text())
        except ValueError:
            continue
        rows.append({k: doc.get(k) for k in ("run", "net", "sets", "games", "made")} | {"birds": len(doc.get("birds", {}))})
    put(OUT / "index.json", {"ratings": rows})
    return rows


def cmd_list(a) -> int:
    rows = write_index()
    if not rows:
        print("bird_rank: no ratings yet")
    for r in rows:
        print(f"  {r['run']:10s} {r['net']:10s} {r['sets']:28s} {r['games']:5d} games  {r['birds']} birds  {r['made']}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", nargs="?", default="all", choices=["all", "play", "rank", "list"])
    ap.add_argument("--run", default="v2a", help="take the run's current best net (default v2a)")
    ap.add_argument("--net", help="a .safetensors net instead of the run's best")
    ap.add_argument("--net-name", help="name of the output folder (default: the net's file name)")
    ap.add_argument("--games", type=int, default=1000)
    ap.add_argument("--threads", type=int, default=3)
    ap.add_argument("--sims", type=int, default=100)
    ap.add_argument("--players", type=int, default=4)
    ap.add_argument("--sets", help="card sets (default: the run's own)")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--bin", help="birdrank binary (default target/release/birdrank)")
    a = ap.parse_args()
    if a.what == "list":
        return cmd_list(a)
    if a.what in ("all", "play"):
        r = cmd_play(a)
        if r != 0 or a.what == "play":
            return r
    return cmd_rank(a)


if __name__ == "__main__":
    sys.exit(main())
