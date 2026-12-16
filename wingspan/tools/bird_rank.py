#!/usr/bin/env python3
"""Bird power rankings: what the AI thinks of each bird, 0-100.

    python3 tools/bird_rank.py --run v2a       # play (resumable) + rank, the run's best net
    python3 tools/bird_rank.py play --run v2-core --games 1000 --threads 3 [--sims 100]
    python3 tools/bird_rank.py rank --run v2a [--net-name gen0012]
    python3 tools/bird_rank.py list            # every rating made so far
    python3 tools/bird_rank.py drift --run v2a --batches gen0012,gen0012-b   # two independent batches compared
    python3 tools/bird_rank.py rank --run v2a --net-name gen0012-2k --merge gen0012,gen0012-b
    python3 tools/bird_rank.py page            # data/birdrank/ranks.json for the ranking list (GUI /ranks)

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


def rate(files: list[Path]) -> tuple[dict, int, int]:
    """Rate every bird from the game logs `files`: (birds, games, players)."""
    tot: dict[int, list[float]] = {}
    n_games = 0
    players = 4
    for line in (ln for f in files for ln in f.read_text().splitlines()):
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
    return birds, n_games, players


def bird_names() -> dict[int, str]:
    try:
        return {b["id"]: b["name"] for b in cards()["birds"]}
    except Exception:
        return {}


def cards(binp: str | None = None) -> dict:
    """The engine's card data (birdrank --cards; the GUI's /api/cards)."""
    for b in [binp, str(ROOT / "data.nosync" / "target-gui" / "release" / "birdrank"), str(ROOT / "target" / "release" / "birdrank")]:
        if b and Path(b).exists():
            r = subprocess.run([b, "--cards"], capture_output=True, text=True)
            if r.returncode == 0:
                return json.loads(r.stdout)
    raise RuntimeError("no birdrank binary for card data")


def cmd_rank(a) -> int:
    if a.net_name:
        name = a.net_name
    else:
        net = Path(a.net) if a.net else best_net(a.run)
        name = net.name.removesuffix(".safetensors")
    d = OUT / a.run / name
    srcs = [OUT / a.run / m for m in a.merge.split(",")] if a.merge else [d]
    files = [s / "games.jsonl" for s in srcs]
    for f in files:
        if not f.exists():
            sys.exit(f"bird_rank: no {f}; run `play` first")
    d.mkdir(parents=True, exist_ok=True)
    birds, n_games, players = rate(files)
    meta_src = srcs[0] / "meta.json"
    meta = json.loads(meta_src.read_text()) if meta_src.exists() else {}
    if a.merge:
        meta["merged"] = a.merge.split(",")
        put(d / "meta.json", meta)
    sets = meta.get("sets") or run_sets(a.run)
    doc = {"run": a.run, "sets": sets, "net": name, "agent": meta.get("agent"), "games": n_games, "players": players,
           "made": time.strftime("%Y-%m-%d %H:%M"), "labels": LABELS, "weights": WEIGHTS,
           "note": "Absolute rating: percentile among the birds with data, over every situation in the games. "
                   "Results is correlation, not cause.",
           "birds": birds}
    if a.merge:
        doc["merged"] = a.merge.split(",")
    put(d / "ranking.json", doc)
    put(OUT / a.run / "latest.json", doc)
    put(OUT / "by-sets" / f"{sets}.json", doc)
    write_index()
    top = sorted(birds.items(), key=lambda kv: -kv[1]["overall"])
    print(f"bird_rank: {len(birds)} birds rated from {n_games} games of {a.run}/{name} ({sets}) -> {OUT / 'by-sets' / (sets + '.json')}")
    names = bird_names()
    for c, v in top[:10]:
        print(f"  {v['overall']:3d}  {names.get(int(c), c)}")
    return 0


def spearman(x: list[float], y: list[float]) -> float:
    def rk(v):
        o = sorted(range(len(v)), key=lambda i: v[i])
        r = [0.0] * len(v)
        i = 0
        while i < len(o):
            j = i
            while j + 1 < len(o) and v[o[j + 1]] == v[o[i]]:
                j += 1
            for k in range(i, j + 1):
                r[o[k]] = (i + j) / 2
            i = j + 1
        return r
    rx, ry = rk(x), rk(y)
    mx, my = sum(rx) / len(rx), sum(ry) / len(ry)
    cov = sum((a - mx) * (b - my) for a, b in zip(rx, ry))
    vx = sum((a - mx) ** 2 for a in rx) ** 0.5
    vy = sum((b - my) ** 2 for b in ry) ** 0.5
    return cov / (vx * vy) if vx and vy else float("nan")


def cmd_drift(a) -> int:
    """How much two independent batches of games disagree (`--batches A,B`)."""
    names_ = a.batches.split(",")
    if len(names_) != 2:
        sys.exit("bird_rank: drift needs --batches A,B")
    ra, ga, _ = rate([OUT / a.run / names_[0] / "games.jsonl"])
    rb, gb, _ = rate([OUT / a.run / names_[1] / "games.jsonl"])
    common = sorted(set(ra) & set(rb), key=int)
    names = bird_names()
    out = {"run": a.run, "batches": names_, "games": [ga, gb], "birds": len(common)}
    x = [ra[c]["overall"] for c in common]
    y = [rb[c]["overall"] for c in common]
    diff = [abs(p - q) for p, q in zip(x, y)]
    out["overall"] = {"spearman": round(spearman(x, y), 3), "mean_abs_diff": round(sum(diff) / len(diff), 1),
                      "median_abs_diff": sorted(diff)[len(diff) // 2],
                      "share_within_10": round(sum(d <= 10 for d in diff) / len(diff), 3)}
    for k in WEIGHTS:
        cc = [c for c in common if k in ra[c]["scales"] and k in rb[c]["scales"]]
        if len(cc) > 2:
            out[k] = round(spearman([ra[c]["scales"][k]["score"] for c in cc], [rb[c]["scales"][k]["score"] for c in cc]), 3)
    for n in (10, 50):
        ta = {c for c, _ in sorted(ra.items(), key=lambda kv: -kv[1]["overall"])[:n]}
        tb = {c for c, _ in sorted(rb.items(), key=lambda kv: -kv[1]["overall"])[:n]}
        ba = {c for c, _ in sorted(ra.items(), key=lambda kv: kv[1]["overall"])[:n]}
        bb = {c for c, _ in sorted(rb.items(), key=lambda kv: kv[1]["overall"])[:n]}
        out[f"top{n}_overlap"] = len(ta & tb)
        out[f"bottom{n}_overlap"] = len(ba & bb)
    big = sorted(common, key=lambda c: -abs(ra[c]["overall"] - rb[c]["overall"]))[:10]
    out["largest_moves"] = [{"bird": names.get(int(c), c), "a": ra[c]["overall"], "b": rb[c]["overall"],
                             "obs": [ra[c]["observations"], rb[c]["observations"]]} for c in big]
    put(OUT / a.run / f"drift-{names_[0]}-vs-{names_[1]}.json", out)
    print(json.dumps(out, indent=1))
    return 0


def cmd_page(a) -> int:
    """data/birdrank/ranks.json: the newest rating of each card-set combination plus the
    card data, for web/ranks.html (served by the GUI at /ranks)."""
    cd = cards(a.bin)
    foods = cd.get("foods", [])
    birds = []
    for b in cd["birds"]:
        f = b["cost"]["food"]
        parts = [f"{n} {foods[i] if i < len(foods) else i}" for i, n in enumerate(f) if n]
        if b["cost"].get("wild"):
            parts.append(f"{b['cost']['wild']} any")
        cost = (" or " if b["cost"].get("either") else " + ").join(parts) or "free"
        birds.append({"id": b["id"], "name": b["name"], "set": b["set"], "points": b["points"], "color": b["color"],
                      "habitats": b["habitats"], "cost": cost, "power": b["power"], "nest": b["nest"],
                      "eggs": b["egg_limit"], "wingspan": b["wingspan"]})
    ratings = []
    for f in sorted((OUT / "by-sets").glob("*.json")):
        doc = json.loads(f.read_text())
        ratings.append(doc)
    page = {"made": time.strftime("%Y-%m-%d %H:%M"), "habitats": cd.get("habitats", []), "birds": birds, "ratings": ratings}
    put(OUT / "ranks.json", page)
    print(f"bird_rank: {OUT / 'ranks.json'}: {len(ratings)} rating(s), {len(birds)} birds")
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
    ap.add_argument("what", nargs="?", default="all", choices=["all", "play", "rank", "list", "drift", "page"])
    ap.add_argument("--merge", help="rank: pool the games of these batch folders (comma-separated) under --net-name")
    ap.add_argument("--batches", help="drift: two batch folders A,B of the same net")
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
    if a.what == "drift":
        return cmd_drift(a)
    if a.what == "page":
        return cmd_page(a)
    if a.what in ("all", "play"):
        r = cmd_play(a)
        if r != 0 or a.what == "play":
            return r
    return cmd_rank(a)


if __name__ == "__main__":
    sys.exit(main())
