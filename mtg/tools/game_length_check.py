#!/usr/bin/env python3
"""Why are our games shorter than 17Lands'? Plays a few arena matchups on a
play run's human decks and compares their length and combat.

Our trained play nets end games in about 7.5 turns per player; 17Lands
players take about 9.3, and the untrained net about 11-14. Two causes are
told apart here:
  - the engine or the decks: then the heuristic bots also play short games;
  - the learned policy (self-play racing: attack everything, block little):
    then the bots play near 17Lands' length, the early nets long games, the
    late nets short ones, with fewer blocks and the loser lower on life.

Arms (each `mtg-play arena` over --deals deals, both seat orders, then the
binary's `stats` replay of the logged games):
  bots          bot:heuristic vs bot:heuristic
  net-iN        the run's net at iteration N against itself, sampled at
                temperature 1 as in training (the first, early ones, latest)
  latest-argmax the latest net against itself, argmax as in evals
  latest-vs-bot the latest net against bot:heuristic

Per arm: turns per player (the game's turn counter / 2; 17Lands counts the
player's own turns) and their spread, win rate on the play and on the draw,
the winner's and loser's final life, attackers and blockers per player
turn, and the share of block declarations with a choice that blocked
nothing. Needs a program with combat counts in `stats` (the commit that added
this tool, or later); older builds leave those columns empty.

The games are played on the engine the run trains on: the newest build of the
run's own program, mtg-play (phase) or aky-play (Antikythera), unless --bin
names another one. The nets play on both, so `--bin .../mtg-play` for a run of
aky-play is a way to compare the engines; the report says what was used.

usage:
  python3.12 mtg/tools/game_length_check.py --run mtg/data.nosync/runs/mac-play-dense \\
      [--out mtg/data.nosync/game-length/mac-play-dense] [--deals 200] [--threads 8] \\
      [--bin mtg/target.nosync/release/mtg-play] [--nets 0,10,20] [--budget-hours H] [--job RUN_DIR]

Resumable: an arm with result.json is skipped; an unfinished arm is redone.
Ctrl-C stops at once and keeps finished arms. Writes OUT/ARM/{arena.json,
games.bin.zst, stats.jsonl, result.json} and OUT/report.md.

As a trainctl job (pause / resume from the dashboard): config.json
{"kind": "job", "iters": N_ARMS, "cmd": ["{py}", "mtg/tools/game_length_check.py",
"--run", "mtg/data.nosync/runs/mac-play-dense", "--threads", "{threads}", "--job", "{run}"]}.
RUN_DIR/STOP stops after the current arm ("now": at once); RUN_DIR/status.json
counts arms; RUN_DIR/log.jsonl has one row per finished arm.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import signal
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/tools"))
from trainctl import EXE, program  # noqa: E402


def run_env(rd: Path) -> dict:
    """The run's MTG_* environment (env.json; {repo}/ paths resolved)."""
    env = dict(os.environ)
    if (rd / "env.json").exists():
        env.update({k: v.replace("{repo}", str(REPO)) for k, v in json.loads((rd / "env.json").read_text()).items()})
    return env


def arms_for(rd: Path, picks: list[int]) -> list[dict]:
    nets = sorted((rd / "nets").glob("i*.safetensors"))
    if not nets:
        sys.exit(f"no nets in {rd / 'nets'}")
    by_iter = {int(re.sub(r"\D", "", p.stem)): p for p in nets}
    latest = max(by_iter)
    arms = [{"name": "bots", "a": "bot:heuristic", "b": "bot:heuristic"}]
    for i in sorted(set(picks) | {latest}):
        it = min(by_iter, key=lambda k: abs(k - i))  # nearest saved net
        name = f"net-i{it}"
        if not any(x["name"] == name for x in arms):
            arms.append({"name": name, "a": f"net:{by_iter[it]}@1", "b": f"net:{by_iter[it]}@1"})
    arms.append({"name": "latest-argmax", "a": f"net:{by_iter[latest]}", "b": f"net:{by_iter[latest]}"})
    arms.append({"name": "latest-vs-bot", "a": f"net:{by_iter[latest]}", "b": "bot:heuristic"})
    return arms


def mean(xs):
    xs = [x for x in xs if x is not None]
    return sum(xs) / len(xs) if xs else None


def summarize(lines: list[dict]) -> dict:
    """One arm's games: length, seat balance, life and combat."""
    games = [x for x in lines if isinstance(x.get("game"), dict) and not x.get("unfinished")]
    out = {"games": len(lines), "finished": len(games), "errors": sum("error" in x for x in lines)}
    if not games:
        return out
    turns, play_w, draw_w, draws, wl, ll, ends = [], [], [], 0, [], [], Counter()
    per = {"attackers": [], "blockers": [], "block_choices": 0, "no_blocks": 0}
    by_policy: dict = {}
    for x in games:
        g = x["game"]
        t, first, win = g["turns"], g.get("first", 0), g.get("winner")
        turns.append(t)
        ends[g.get("end", "?")] += 1
        if win is None:
            draws += 1
        else:
            (play_w if win == first else draw_w).append(1)
            (draw_w if win == first else play_w).append(0)
            life = g.get("life") or []
            if len(life) == 2:
                wl.append(life[win]); ll.append(life[1 - win])
        for p in (0, 1):
            own = math.ceil(t / 2) if p == first else t // 2  # that player's own turns
            pol = (x.get("policies") or [None, None])[p]
            b = by_policy.setdefault(str(pol), {"turns": 0, "attackers": 0, "blockers": 0, "block_choices": 0, "no_blocks": 0, "seats": 0})
            b["seats"] += 1
            b["turns"] += own
            for k in ("attackers", "blockers", "block_choices", "no_blocks"):
                if k in g:
                    b[k] += g[k][p]
            if "attackers" in g and own:
                per["attackers"].append(g["attackers"][p] / own)
                per["blockers"].append(g["blockers"][p] / own)
            if "block_choices" in g:
                per["block_choices"] += g["block_choices"][p]
                per["no_blocks"] += g["no_blocks"][p]
    tp = sorted(t / 2 for t in turns)
    q = lambda f: tp[min(len(tp) - 1, int(f * len(tp)))]
    out.update({
        "turns_per_player": round(mean(tp), 3), "turns_p10": q(0.1), "turns_median": q(0.5), "turns_p90": q(0.9),
        "turn_hist": dict(sorted(Counter(math.ceil(t / 2) for t in turns).items())),
        "win_on_play": round(mean(play_w), 4) if play_w else None, "win_on_draw": round(mean(draw_w), 4) if draw_w else None,
        "draws": draws, "ends": dict(ends),
        "winner_life": round(mean(wl), 2) if wl else None, "loser_life": round(mean(ll), 2) if ll else None,
        "attackers_per_turn": round(mean(per["attackers"]), 3) if per["attackers"] else None,
        "blockers_per_turn": round(mean(per["blockers"]), 3) if per["blockers"] else None,
        "no_block_share": round(per["no_blocks"] / per["block_choices"], 3) if per["block_choices"] else None,
        "by_policy": {k: {"attackers_per_turn": round(v["attackers"] / v["turns"], 3) if v["turns"] else None,
                          "blockers_per_turn": round(v["blockers"] / v["turns"], 3) if v["turns"] else None,
                          "no_block_share": round(v["no_blocks"] / v["block_choices"], 3) if v["block_choices"] else None,
                          "seats": v["seats"]} for k, v in by_policy.items()},
    })
    return out


def report(out: Path, arms: list[dict], ref: dict | None, run: Path):
    f = lambda v, d=2: "" if v is None else (f"{v:.{d}f}" if isinstance(v, float) else str(v))
    rows = ["| arm | games | turns/player | p10–p90 | win on play | win on draw | winner life | loser life | attackers/turn | blockers/turn | no-block share |",
            "|---|---|---|---|---|---|---|---|---|---|---|"]
    for x in arms:
        rp = out / x["name"] / "result.json"
        if not rp.exists():
            rows.append(f"| {x['name']} | not run | | | | | | | | | |")
            continue
        r = json.loads(rp.read_text())
        rows.append(f"| {x['name']} | {r.get('finished')} | {f(r.get('turns_per_player'))} | {f(r.get('turns_p10'), 1)}–{f(r.get('turns_p90'), 1)} | "
                    f"{f(r.get('win_on_play'), 3)} | {f(r.get('win_on_draw'), 3)} | {f(r.get('winner_life'), 1)} | {f(r.get('loser_life'), 1)} | "
                    f"{f(r.get('attackers_per_turn'))} | {f(r.get('blockers_per_turn'))} | {f(r.get('no_block_share'))} |")
    if ref:
        rows.append(f"| 17Lands | {ref.get('games')} | {f(ref.get('mean_turns'))} | | {f(ref.get('win_on_play'), 3)}* | {f(ref.get('win_on_draw'), 3)}* | | | | | |")
    text = (f"# Game length check: {run.name}, played by {(out / 'program.txt').read_text()}\n\n" + "\n".join(rows) +
            "\n\nTurns per player: the game's turn counter / 2 (17Lands counts the player's own turns)."
            "\n*17Lands rates are the 17Lands player's own (they win about 55%), so both are above 0.5; compare the gap."
            "\n\nReading it: if `bots` is near 17Lands' length, the engine and decks are not what makes our games short."
            " If the early nets play long games and the late ones short, with more attackers and fewer blockers per turn,"
            " a higher no-block share and a lower loser life, the net learned to race.\n")
    (out / "report.md").write_text(text)
    return text


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--run", required=True, help="a play run directory (its nets and env.json)")
    ap.add_argument("--out")
    ap.add_argument("--deals", type=int, default=200)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--seed", type=int, default=11)
    ap.add_argument("--bin", help="default: the run's own program, from mtg/target.nosync/release")
    ap.add_argument("--nets", default="0,10,20", help="iterations whose nets play themselves (nearest saved; the latest is always added)")
    ap.add_argument("--budget-hours", type=float, help="stop after the arm that passes this much running time")
    ap.add_argument("--job", help="trainctl job directory: pid, status.json, log.jsonl, STOP")
    a = ap.parse_args()

    rd = Path(a.run).resolve()
    out = Path(a.out).resolve() if a.out else REPO / "mtg/data.nosync/game-length" / rd.name
    binp = Path(a.bin) if a.bin else REPO / "mtg/target.nosync/release" / (program(json.loads((rd / "config.json").read_text())) + EXE)
    if not binp.exists() and binp.with_suffix(".exe").exists():
        binp = binp.with_suffix(".exe")
    if not binp.exists():
        sys.exit(f"{binp} doesn't exist: build it first")
    # An arm that is done isn't played again: never add another engine's games to the same folder.
    used = out / "program.txt"
    if used.exists() and used.read_text() != binp.stem:
        sys.exit(f"{out} holds games of {used.read_text()}, not {binp.stem}: give another --out")
    if not used.exists() and any(out.glob("*/result.json")) and binp.stem != "mtg-play":
        sys.exit(f"{out} holds games of mtg-play, not {binp.stem}: give another --out")  # made before this was written down
    env = run_env(rd)
    m = re.match(r"set:([A-Za-z0-9]+)$", env.get("MTG_FORMAT", ""))
    rf = REPO / "mtg/data.nosync/human" / f"{m.group(1).lower()}-17l-reference.json" if m else None
    ref = json.loads(rf.read_text()) if rf and rf.exists() else None
    arms = arms_for(rd, [int(x) for x in a.nets.split(",") if x.strip()])
    out.mkdir(parents=True, exist_ok=True)
    used.write_text(binp.stem)  # only now: a call that can't play leaves no trace
    (out / "arms.json").write_text(json.dumps(arms, indent=1))

    job = Path(a.job) if a.job else None
    stop = job / "STOP" if job else None
    if job:
        (job / "ppo.pid").write_text(str(os.getpid()))
    budget_used = float(json.loads((out / "budget.json").read_text())["secs"]) if (out / "budget.json").exists() else 0.0
    secs: list[float] = []

    def done_count():
        return sum((out / x["name"] / "result.json").exists() for x in arms)

    def status(note=""):
        if not job:
            return
        n, spa = done_count(), mean(secs)
        st = {"run": job.name, "iter": n, "iters": len(arms), "sec_per_iter": spa, "eta_s": (len(arms) - n) * spa if spa else None,
              "updated": time.strftime("%F %T"), "note": note}
        tmp = job / "status.json.tmp"; tmp.write_text(json.dumps(st)); os.replace(tmp, job / "status.json")

    def kill(p):
        if os.name == "nt":
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True)
        else:
            os.killpg(p.pid, signal.SIGKILL)
        p.wait()

    def run_cmd(cmd, stdout) -> int | None:
        """Run a step; None if it was stopped (STOP "now" or Ctrl-C)."""
        p = subprocess.Popen(cmd, env=env, stdout=stdout, text=True, start_new_session=os.name != "nt")
        try:
            while p.poll() is None:
                if stop and stop.exists() and "now" in stop.read_text():
                    kill(p)
                    return None
                time.sleep(2)
        except KeyboardInterrupt:
            kill(p)
            return None
        return p.returncode

    status("starting")
    for x in arms:
        d = out / x["name"]
        if (d / "result.json").exists():
            continue
        if stop and stop.exists():
            break
        if a.budget_hours and budget_used >= a.budget_hours * 3600:
            status("time budget used"); print("time budget used; rerun with a larger --budget-hours to go on")
            break
        d.mkdir(exist_ok=True)
        for f in ("games.bin.zst", "stats.jsonl", "stats.jsonl.tmp", "arena.json"):
            (d / f).unlink(missing_ok=True)  # an unfinished arm starts over
        status(f"playing {x['name']}"); print(f"{x['name']}: {x['a']} vs {x['b']}", flush=True)
        t0 = time.time()
        rc = run_cmd([str(binp), "arena", "--a", x["a"], "--b", x["b"], "--deals", str(a.deals), "--threads", str(a.threads),
                      "--seed", str(a.seed), "--log", str(d / "games.bin.zst"), "--out", str(d / "arena.json"), "--quiet"], subprocess.DEVNULL)
        if rc is None:
            status("paused"); print("stopped; run again to resume"); return
        if rc != 0:
            status(f"{x['name']}: arena failed (exit {rc})"); sys.exit(f"{x['name']}: arena failed (exit {rc})")
        status(f"replaying {x['name']}")
        with open(d / "stats.jsonl.tmp", "w") as fo:
            rc = run_cmd([str(binp), "stats", "--log", str(d / "games.bin.zst"), "--threads", str(a.threads)], fo)
        if rc is None:
            status("paused"); print("stopped; run again to resume"); return
        if rc != 0:
            status(f"{x['name']}: stats failed (exit {rc})"); sys.exit(f"{x['name']}: stats failed (exit {rc})")
        os.replace(d / "stats.jsonl.tmp", d / "stats.jsonl")
        lines = [json.loads(l) for l in (d / "stats.jsonl").read_text().splitlines() if l.strip()]
        r = {"arm": x, "deals": a.deals, **summarize(lines)}
        r["arena"] = json.loads((d / "arena.json").read_text()) if (d / "arena.json").exists() else None
        tmp = d / "result.json.tmp"; tmp.write_text(json.dumps(r, indent=1)); os.replace(tmp, d / "result.json")
        took = time.time() - t0
        secs.append(took); budget_used += took
        (out / "budget.json").write_text(json.dumps({"secs": budget_used}))
        print(f"  {r.get('finished')} games, {r.get('turns_per_player')} turns/player, {took:.0f}s", flush=True)
        if job:
            with open(job / "log.jsonl", "a") as fl:
                fl.write(json.dumps({"iter": done_count(), "arm": x["name"], "turns_per_player": r.get("turns_per_player"),
                                     "attackers_per_turn": r.get("attackers_per_turn"), "blockers_per_turn": r.get("blockers_per_turn"),
                                     "no_block_share": r.get("no_block_share"), "collect_s": round(took, 1), "update_s": 0}) + "\n")
        report(out, arms, ref, rd)
    print(report(out, arms, ref, rd))
    status("paused" if stop and stop.exists() else "finished" if done_count() == len(arms) else "stopped")


if __name__ == "__main__":
    main()
