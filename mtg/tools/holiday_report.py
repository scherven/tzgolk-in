#!/usr/bin/env python3
"""Fills the data files of the holiday report page (mtg/HOLIDAY_PLAN.md), in mtg/data.nosync/holiday/report.

usage: python3.12 mtg/tools/holiday_report.py collect            # needs, run, progress, signs, fixes, health (about 10 s)
       python3.12 mtg/tools/holiday_report.py decide "WHAT" --why "..." [--instead "..."] [--by "Card sweep"]
       python3.12 mtg/tools/holiday_report.py puzzles NET --name "Cycle 1"      # NET.safetensors plays all puzzles
       python3.12 mtg/tools/holiday_report.py puzzles --baseline                # the players a net is compared with

collect writes
  needs.json     what only the user can fix: the warnings of holiday_status.py, then the lines of holiday/NEEDS.md
                 ("- text"; whoever adds a line takes it out again)
  run.json       one row: the training run that is going, or the last one, and the rules engine it plays on
  progress.json  its matches so far: games played, opponent, win rate, 95% range, engine (always the run's own)
  signs.json     the warning signs of MODEL_TRAINING_PLAN.md, each "fine", "look at this", "too early" or "not measured"
  fixes.json     what became of the card fixes handed to the tester
  health.json    both computers
decide adds a decision to holiday/decisions.jsonl, which only grows, and writes decisions.json (newest first). collect says
so when the newest check-in has no decision: leaving everything as it is counts as one.
puzzles writes puzzles.json (one row per player, solved in all three tries) and keeps the names in holiday/puzzles-solved.json.
They are played in phase, for every net: a net from aky-play (Antikythera) reads the same positions there. So all rows of
that table, and phase's AI among them, can be compared, whatever a run trained on. play_habits.py works the same way.

A file that can't be filled (the PC doesn't answer) keeps its old content, and the program says so and ends with code 1.
"""
import argparse
import json
import math
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/tools"))
import holiday_status as hs
import trainctl

MTG = REPO / "mtg"
HOLIDAY = MTG / "data.nosync/holiday"
OUT = HOLIDAY / "report"
SWEEP = MTG / "data.nosync/sweep"
OLD_NET = MTG / "data.nosync/runs/play-steps/nets/i00080.safetensors"
LEVELS = {"floor": 30, "flash": 4, "easy": 20, "medium": 20, "hard": 20}
TRIES = 3
KINDS = {"priority": "playing cards", "attack": "attacking", "block": "blocking", "mulligan": "opening hands", "target": "choosing targets"}


def write(name: str, rows, where: Path | None = None):
    where = where or OUT
    where.mkdir(parents=True, exist_ok=True)
    tmp = where / f".{name}.tmp"
    tmp.write_text(json.dumps(rows, indent=1, allow_nan=False))
    os.replace(tmp, where / name)


def read(p: Path, default):
    try:
        return json.loads(p.read_text())
    except FileNotFoundError:
        return default


def mean(xs):
    xs = [x for x in xs if isinstance(x, (int, float)) and math.isfinite(x)]
    return sum(xs) / len(xs) if xs else None


# ---------------------------------------------------------------- what needs the user

def needs(s: dict) -> list:
    rows = [{"what": w} for w in dict.fromkeys(hs.warnings(s))]
    try:
        lines = (HOLIDAY / "NEEDS.md").read_text().splitlines()
    except FileNotFoundError:
        lines = []
    return rows + [{"what": l[2:].strip()} for l in lines if l.startswith("- ") and l[2:].strip()]


# ---------------------------------------------------------------- the run

def run_file(cfg: dict, machine: str, run: str, name: str) -> str:
    """A text file of a run, from the computer it is on. Empty if there is none."""
    if machine == cfg["name"]:
        p = REPO / "mtg/data.nosync/runs" / run / name
        return p.read_text() if p.exists() else ""
    url = cfg["peers"][machine].rstrip("/") + "/api/file?" + urllib.parse.urlencode({"run": run, "path": name})
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers={"X-Token": cfg["token"]}), timeout=60) as r:
            return r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError:  # no such file
        return ""


def engine_of(cfg: dict, machine: str, run: str) -> str:
    """The rules engine a run plays on. A run that doesn't say is an error, never a guess."""
    name = trainctl.program(json.loads(run_file(cfg, machine, run, "config.json")))
    return {"phase": "phase", "antikythera": "Antikythera"}[trainctl.ENGINES[name]]


def log_of(cfg: dict, machine: str, run: str) -> list:
    """All rows of a run's log.jsonl. The server's /api/log leaves the nested values out, so take the file."""
    rows = []
    for line in run_file(cfg, machine, run, "log.jsonl").splitlines():
        try:
            r = json.loads(line)
        except ValueError:
            continue
        if "iter" in r and "games" in r:  # a job's log has steps instead
            rows.append(r)
    return rows


def current(cfg: dict, s: dict) -> tuple:
    """(computer, its status row, log) of the Magic training run that is going, else of the one that reported last. Runs of
    other games (brass, wingspan) are none of this report's business."""
    runs = [(m, r) for m, x in s["machines"].items() if x["answers"] for r in x["runs"] if not r["bin"] or r["bin"] in trainctl.ENGINES]
    runs.sort(key=lambda mr: (not mr[1]["running"], mr[1]["since_update_s"] if mr[1]["since_update_s"] is not None else 1e12))
    for m, r in runs[:12]:
        log = log_of(cfg, m, r["run"])
        if log:
            away = [n for n, x in s["machines"].items() if not x["answers"]]
            if away and not r["running"]:  # the latest run is probably there: an older one would mislead
                raise RuntimeError(f"{', '.join(away)} doesn't answer")
            return m, r, log
    return None, None, []


def opponent(e: dict) -> str:
    v = e["vs"]
    return ("its earlier version" if v == "past" else "phase's AI" if "phase" in v else "the simple bot" if "heuristic" in v
            else "the rules alone" if v.endswith("floor") else "the old net" if "net" in v else v)


def run_rows(m: str, r: dict, log: list, evals: list, engine: str | None = None) -> tuple:
    total, at = 0, {0: 0}
    for x in log:
        total += x["games"]
        at[x["iter"]] = total
    secs = sum(x.get("collect_s", 0) + x.get("update_s", 0) for x in log)
    left = max(0, (r["iters"] or 0) - log[-1]["iter"])
    recent = log[-5:]
    rate = sum(x["games"] for x in recent) / max(1e-9, sum(x.get("collect_s", 0) + x.get("update_s", 0) for x in recent))
    end = time.time() + left * recent[-1]["games"] / max(rate, 1e-9)
    state = "running" if r["running"] else "finished" if r["iters"] and not left else "stopped early"
    now = {"run": r["run"], "engine": engine, "computer": m, "state": state, "games": total,
           "games_planned": total + left * recent[-1]["games"] if r["iters"] else None,
           "share": round(log[-1]["iter"] / r["iters"], 4) if r["iters"] else None,
           "games_per_second": round(rate, 1), "hours": round(secs / 3600, 1),
           "ends": time.strftime("%a %b %-d, %H:%M", time.localtime(end)) if r["running"] and r["iters"] else None,
           "updated": r["updated"]}
    prog = [{"games": at[e["iter"]], "against": opponent(e), "win": round(e["win"], 4), "ci": round(e.get("win_ci95") or 0, 4), "engine": engine}
            for e in evals if e["iter"] in at and "win" in e]
    return now, prog


# ---------------------------------------------------------------- warning signs

def signs(log: list, prog: list, puzzles: list, solved: dict, habits: dict) -> list:
    """Thresholds are deliberately wide: they catch a broken run, not a mediocre one."""
    rows, last = [], log[-3:]
    early = len(log) < 5

    def add(sign, state, says):
        rows.append({"sign": sign, "state": state, "says": says})

    p = mean([(x.get("flags") or {}).get("pass", {}).get("taken") for x in last])
    if p is None:
        add("Always or never passing", "not measured", "This run's log doesn't record it.")
    else:
        add("Always or never passing", "look at this" if p < 0.05 or p > 0.95 else "fine", f"It passes {p:.0%} of the times it could also do something.")

    played = [(n, h) for n, h in habits.items() if h["kind"] == "cycle"]
    if not played:
        add("Always attacking", "too early", "Measured in recorded games once a run has finished.")
    else:
        n, h = played[-1]
        none = h["combat"]["none"]
        add("Always attacking", "not measured" if none is None else "look at this" if none < 0.03 or none > 0.6 else "fine",
            "It never had an attack to decide." if none is None else f"{n} stays home in {none:.0%} of the turns it could attack.")

    ent = {k: mean([(x.get("kinds") or {}).get(k, {}).get("ent") for x in last]) for k in KINDS}
    before = {k: mean([(x.get("kinds") or {}).get(k, {}).get("ent") for x in log[-13:-10]]) for k in KINDS}
    known = {k: v for k, v in ent.items() if v is not None}
    if not known:
        add("Too certain about one kind of decision", "not measured", "This run's log doesn't record it.")
    else:
        bad = [KINDS[k] for k, v in known.items() if v < 0.03 or (before[k] and before[k] > 0.1 and v < 0.4 * before[k])]
        low = min(known, key=known.get)
        add("Too certain about one kind of decision", "look at this" if bad else "too early" if early else "fine",
            f"It has almost stopped trying alternatives when {', '.join(bad)}." if bad else f"It still tries alternatives everywhere, least for {KINDS[low]}.")

    c = mean([x.get("critic_ev_hold") for x in last])
    if c is None:
        add("Can't tell who is winning", "not measured", "This run's log doesn't record it.")
    else:
        add("Can't tell who is winning", "too early" if early and c < 0.05 else "look at this" if c < 0.05 else "fine",
            f"On games it hasn't learned from, it explains {max(0, c):.0%} of who wins. A pure guess explains 0%.")

    past = [e for e in prog if e["against"] == "its earlier version"]
    if not past:
        add("Losing to its own earlier version", "too early", "No match against an earlier version yet.")
    else:
        e = past[-1]
        add("Losing to its own earlier version", "look at this" if e["win"] + e["ci"] < 0.5 else "fine", f"It wins {e['win']:.1%} (±{100 * e['ci']:.1f}) of games against it.")

    if len(played) < 2:
        add("More obvious mistakes than before", "too early", "Needs two finished runs to compare.")
    else:
        (a, x), (b, y) = [(n, h["mistakes"]["all"]) for n, h in played[-2:]]
        games = [h["games"] for _, h in played[-2:]]
        se = math.sqrt(100 * x / games[0] + 100 * y / games[1])  # per 100 games, counts as Poisson
        add("More obvious mistakes than before", "look at this" if y - x > 3 * se else "fine", f"{b} makes {y:.0f} per 100 games, {a} made {x:.0f}.")

    nets = [r["player"] for r in puzzles if r["kind"] == "cycle"]
    if len(nets) < 2:
        add("Failing a puzzle it used to solve", "too early", "Needs two finished runs to compare.")
    else:
        lost = sorted(set(solved[nets[-2]]) - set(solved[nets[-1]]))
        add("Failing a puzzle it used to solve", "look at this" if lost else "fine",
            f"{len(lost)} that {nets[-2]} solved: {', '.join(lost[:6])}{' and more' if len(lost) > 6 else ''}." if lost else f"{nets[-1]} solves everything {nets[-2]} did.")
    return rows


# ---------------------------------------------------------------- card fixes

def fixes() -> list:
    count = {k: [0, 0] for k in ("Accepted", "Passed the quick tests, full run to come", "Sent back to be fixed", "Accepted, but broke a loop test",
                                 "Not judged, the engine failed without it too", "Waiting to be tested")}

    def add(k, x):
        count[k][0] += 1
        count[k][1] += len(x["cards"])
    for p in (SWEEP / "reports").glob("[ab]-[0-9]*.json"):
        x = read(p, None)
        r = x["result"]
        add("Accepted, but broke a loop test" if r.startswith("accepted, but") else "Accepted" if r == "accepted" else "Passed the quick tests, full run to come" if r.startswith("passed quick")
            else "Not judged, the engine failed without it too" if r.startswith("not judged") else "Sent back to be fixed", x)
    for p in (SWEEP / "inbox").glob("[ab]-[0-9]*.json"):
        add("Waiting to be tested", read(p, None))
    always = ("Accepted", "Sent back to be fixed", "Waiting to be tested")
    return [{"state": k, "fixes": n, "cards": c} for k, (n, c) in count.items() if n or k in always]


# ---------------------------------------------------------------- decisions

def decide(what: str, why: str, instead: str = "", by: str = "Check-in", when: str = ""):
    if not what.strip() or not why.strip():
        sys.exit("a decision needs what and --why")
    if when:
        time.strptime(when, "%Y-%m-%d %H:%M")
    row = {"when": when or time.strftime("%Y-%m-%d %H:%M"), "by": by, "decision": what.strip(), "why": why.strip(), "instead": instead.strip() or None}
    HOLIDAY.mkdir(parents=True, exist_ok=True)
    with (HOLIDAY / "decisions.jsonl").open("a") as f:
        f.write(json.dumps(row) + "\n")
    write("decisions.json", decisions())
    print(json.dumps(row))


def decisions() -> list:
    try:
        rows = [json.loads(l) for l in (HOLIDAY / "decisions.jsonl").read_text().splitlines() if l.strip()]
    except FileNotFoundError:
        return []
    return sorted(reversed(rows), key=lambda r: r["when"], reverse=True)


def undecided() -> str | None:
    """The newest check-in, if no decision was logged in the three hours before it or since."""
    rows = read(OUT / "checkins.json", [])
    if not rows:
        return None
    t = lambda s: time.mktime(time.strptime(s, "%Y-%m-%d %H:%M"))
    return None if any(t(d["when"]) > t(rows[0]["when"]) - 3 * 3600 for d in decisions()) else rows[0]["when"]


# ---------------------------------------------------------------- all of it

def collect() -> int:
    failed = []

    def part(name, f):
        try:
            write(f"{name}.json", f())
        except Exception as e:
            failed.append(f"{name}: {type(e).__name__}: {str(e)[:200]}")

    cfg = trainctl.load_cfg()
    s = hs.collect()
    part("needs", lambda: needs(s))
    part("health", lambda: hs.health_rows(s))
    part("fixes", fixes)
    part("decisions", decisions)
    try:
        m, r, log = current(cfg, s)
        if log:
            evals = trainctl.call(f"http://127.0.0.1:{cfg['port']}", "evals", {"run": r["run"], "machine": m}, cfg["token"])
            now, prog = run_rows(m, r, log, evals, engine_of(cfg, m, r["run"]))
            part("run", lambda: [now])
            part("progress", lambda: prog)
            part("signs", lambda: signs(log, prog, read(OUT / "puzzles.json", []), read(HOLIDAY / "puzzles-solved.json", {}), read(HOLIDAY / "habits.json", {})))
        else:
            failed.append("run, progress, signs: no training run found")
    except Exception as e:
        failed.append(f"run, progress, signs: {type(e).__name__}: {str(e)[:200]}")
    for n in ("needs", "run", "signs", "fixes"):
        print(f"{n}: {json.dumps(read(OUT / f'{n}.json', None))[:1500]}")
    for f in failed:
        print("NOT UPDATED", f)
    if (w := undecided()):
        print(f"NO DECISION LOGGED for the check-in of {w}. Add each one with `decide`, also when everything stays as it is, then run collect again.")
    return 1 if failed else 0


# ---------------------------------------------------------------- puzzles

def play(agents: dict, threads: int) -> dict:
    """{name: {level: [solved puzzles]}} for {name: agent}."""
    exe = MTG / "target.nosync/release/mtg"
    out = {n: {} for n in agents}
    env = {**os.environ, "MTG_FORMAT": "set:FDN", "MTG_FLOOR_QUICK": "0"}
    with tempfile.TemporaryDirectory() as d:
        for level, n in LEVELS.items():
            r = subprocess.run(["nice", "-n", "10", exe, "puzzles", "--format", "set:FDN", "--file", f"puzzles/{level}.json", "--agents", ",".join(agents.values()),
                                "--runs", str(TRIES), "--threads", str(threads), "--out-dir", d], cwd=MTG, env=env, capture_output=True, text=True, timeout=900)
            if r.returncode or "bad agent" in r.stderr:
                sys.exit(f"{level} puzzles failed: {r.stderr[-600:]}")
            got = json.loads((Path(d) / "puzzles-summary.json").read_text())
            for name, agent in agents.items():
                ps = got[agent]["puzzles"]
                if len(ps) != n:
                    sys.exit(f"{level}: {len(ps)} puzzles, expected {n}. Change LEVELS and the page's table heads.")
                out[name][level] = [p["puzzle"] for p in ps if p["passed"] == p["runs"]]
    return out


def puzzles(a):
    if a.baseline:
        agents = {"The old net, with the rules": f"net:play={OLD_NET}+floor", "The rules alone": "floor", "Phase's AI": "phase:hard"}
    else:
        if not a.net or not a.net.exists() or not a.name:
            sys.exit("puzzles wants an existing NET.safetensors and --name")
        agents = {a.name: f"net:play={a.net.resolve()}+floor"}
    got = play(agents, a.threads)
    rows, solved = read(OUT / "puzzles.json", []), read(HOLIDAY / "puzzles-solved.json", {})
    for name, by in got.items():
        n = {k: len(v) for k, v in by.items()}
        row = {"player": name, "kind": "baseline" if a.baseline else "cycle", **n, "all": sum(n.values())}
        i = next((i for i, r in enumerate(rows) if r["player"] == name), None)
        if i is None:
            rows.append(row)
        else:
            rows[i] = row
        solved[name] = sorted(x for v in by.values() for x in v)
        print(row)
    rows.sort(key=lambda r: r["kind"] == "cycle")  # baselines first, cycles in the order they came
    write("puzzles.json", rows)
    write("puzzles-solved.json", solved, HOLIDAY)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("collect")
    p = sub.add_parser("decide")
    p.add_argument("what")
    p.add_argument("--why", required=True)
    p.add_argument("--instead", default="", help="what else was considered, and why not")
    p.add_argument("--by", default="Check-in")
    p.add_argument("--when", default="", help="YYYY-MM-DD HH:MM, if it was decided earlier")
    p = sub.add_parser("puzzles")
    p.add_argument("net", nargs="?", type=Path)
    p.add_argument("--name")
    p.add_argument("--baseline", action="store_true")
    p.add_argument("--threads", type=int, default=5)
    a = ap.parse_args()
    if a.cmd == "collect":
        sys.exit(collect())
    if a.cmd == "decide":
        decide(a.what, a.why, a.instead, a.by, a.when)
        sys.exit()
    puzzles(a)
