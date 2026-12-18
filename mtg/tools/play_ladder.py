#!/usr/bin/env python3
"""A round robin between play policies on human decks: which training recipe
plays best?

usage: python3.12 mtg/tools/play_ladder.py PLAYERS.json [--deals 300] [--threads N] [--job RUN_DIR]

PLAYERS.json: {"out": DIR, "env": {MTG_* (paths may use {repo}/)},
"players": {"name": SPEC, ...}} with SPEC an arena policy spec (net:PATH,
bot:heuristic; {repo}/ allowed). Every pair plays `mtg-play arena` over
--deals deals, both seat orders; DIR/pairs/A__B.json keeps each result, so a
rerun skips finished pairs (Ctrl-C or RUN_DIR/STOP "now" stops at once; any
other STOP after the current pair). DIR/ladder.json and DIR/ladder.md: each
player's mean win rate and a Bradley-Terry rating (Elo scale, the first
player at 0), and the full win-rate table.

As a trainctl job: config.json {"kind": "job", "iters": N_PAIRS, "cmd":
["{py}", "mtg/tools/play_ladder.py", PLAYERS, "--threads", "{threads}",
"--job", "{run}"]}.
"""
from __future__ import annotations

import argparse
import itertools
import json
import math
import os
import signal
import subprocess
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""


def fit_bt(names, res, iters=500):
    """Bradley-Terry strengths from pairwise (wins, games); Elo scale, names[0] = 0."""
    r = {n: 0.0 for n in names}
    for _ in range(iters):
        for n in names:
            w = sum(res[(n, m)][0] for m in names if (n, m) in res)
            d = sum(res[(n, m)][1] / (math.exp(r[n]) + math.exp(r[m])) for m in names if (n, m) in res)
            if w > 0 and d > 0:
                r[n] = math.log(w / d)
        base = r[names[0]]
        r = {n: v - base for n, v in r.items()}
    return {n: round(v * 400 / math.log(10)) for n, v in r.items()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("players")
    ap.add_argument("--deals", type=int, default=300)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--seed", type=int, default=31)
    ap.add_argument("--bin", default=str(REPO / f"mtg/target.nosync/release/mtg-play{EXE}"))
    ap.add_argument("--job")
    a = ap.parse_args()
    cfg = json.loads(Path(a.players).read_text())
    rp = lambda s: s.replace("{repo}", str(REPO))
    out = Path(rp(cfg["out"])); (out / "pairs").mkdir(parents=True, exist_ok=True)
    players = {k: rp(v) for k, v in cfg["players"].items()}
    names = list(players)
    env = dict(os.environ, **{k: rp(v) for k, v in cfg.get("env", {}).items()})
    pairs = list(itertools.combinations(names, 2))
    job = Path(a.job) if a.job else None
    stop = job / "STOP" if job else None
    if job:
        (job / "ppo.pid").write_text(str(os.getpid()))
    secs = []

    def ndone():
        return sum((out / "pairs" / f"{x}__{y}.json").exists() for x, y in pairs)

    def status(note):
        if job:
            spa = sum(secs) / len(secs) if secs else None
            st = {"run": job.name, "iter": ndone(), "iters": len(pairs), "sec_per_iter": spa,
                  "eta_s": (len(pairs) - ndone()) * spa if spa else None, "updated": time.strftime("%F %T"), "note": note}
            tmp = job / "status.json.tmp"; tmp.write_text(json.dumps(st)); os.replace(tmp, job / "status.json")

    def kill(p):
        if os.name == "nt":
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True)
        else:
            os.killpg(p.pid, signal.SIGKILL)
        p.wait()

    status("starting")
    for x, y in pairs:
        f = out / "pairs" / f"{x}__{y}.json"
        if f.exists():
            continue
        if stop and stop.exists():
            status("paused"); return
        status(f"{x} vs {y}")
        t0 = time.time()
        p = subprocess.Popen([a.bin, "arena", "--a", players[x], "--b", players[y], "--deals", str(a.deals), "--threads", str(a.threads),
                              "--seed", str(a.seed), "--quiet"], env=env, stdout=subprocess.PIPE, text=True,
                             start_new_session=os.name != "nt")
        try:
            while p.poll() is None:
                if stop and stop.exists() and "now" in stop.read_text():
                    kill(p); status("paused"); return
                time.sleep(2)
        except KeyboardInterrupt:
            kill(p); status("paused"); print("stopped; run again to resume"); return
        if p.returncode:
            status(f"{x} vs {y} failed (exit {p.returncode})"); raise SystemExit(f"{x} vs {y}: arena failed")
        r = json.loads(p.stdout.read())
        tmp = f.with_suffix(".tmp"); tmp.write_text(json.dumps(r)); os.replace(tmp, f)
        secs.append(time.time() - t0)
        print(f"{x} vs {y}: {r['win']:.3f} ({r['games']} games, {secs[-1]:.0f}s)", flush=True)
        if job:
            with open(job / "log.jsonl", "a") as fl:
                fl.write(json.dumps({"iter": ndone(), "pair": f"{x} vs {y}", "win": r["win"], "collect_s": round(secs[-1], 1), "update_s": 0}) + "\n")
    res = {}
    for x, y in pairs:
        f = out / "pairs" / f"{x}__{y}.json"
        if not f.exists():
            continue
        r = json.loads(f.read_text()); g = r["games"]; w = r["win"] * g  # draws count half
        res[(x, y)] = (w, g); res[(y, x)] = (g - w, g)
    elo = fit_bt(names, res)
    mean = {n: round(sum(res[(n, m)][0] for m in names if (n, m) in res) / max(1, sum(res[(n, m)][1] for m in names if (n, m) in res)), 3) for n in names}
    order = sorted(names, key=lambda n: -elo[n])
    (out / "ladder.json").write_text(json.dumps({"elo": elo, "mean_win": mean, "players": players, "deals": a.deals,
                                                 "table": {f"{x}|{y}": round(w / g, 3) for (x, y), (w, g) in res.items()}}, indent=1))
    lines = ["| player | Elo | mean win | " + " | ".join(order) + " |", "|---|---|---|" + "---|" * len(order)]
    for n in order:
        lines.append(f"| {n} | {elo[n]} | {mean[n]} | " + " | ".join("" if n == m else f"{res[(n, m)][0] / res[(n, m)][1]:.2f}" if (n, m) in res else "" for m in order) + " |")
    (out / "ladder.md").write_text(f"# Play ladder ({a.deals} deals per pair, both seats)\n\nRow's win rate against the column.\n\n" + "\n".join(lines) + "\n")
    print("\n".join(lines))
    status("finished" if ndone() == len(pairs) else "stopped")


if __name__ == "__main__":
    main()
