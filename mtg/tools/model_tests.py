#!/usr/bin/env python3
"""The small training tests for "the model" (mtg/MODEL_TRAINING_PLAN.md, step 2), as one queue that moves to the PC.

usage: python3.12 mtg/tools/model_tests.py make JOB_DIR [--games 1000 --iters 60 --deals 2000 --prefix mt]
       python3.12 mtg/tools/model_tests.py plan JOB_DIR      (a step of the queue: after the speed pilots)
       python3.12 mtg/tools/model_tests.py report JOB_DIR    (any time; also the queue's last step)

Then `trainctl.py switch JOB pc`. Arms, two seeds each, all from random weights:

  A  the base recipe on the rules floor (mode 4)
  B  the same without the floor (mode 1): neither bans nor advice in training
  C  A, only the quarter of decisions with the largest |advantage| steers the policy (--adv-keep 0.25)
  D  A, four times the games per update and one pass over them

Equal machine time: short pilots measure A, B and D (C costs what A does), and `plan` gives B and D the iterations that
fit in A's time. A plays ITERS iterations of GAMES games. Learning rate, averaging and the past-net schedule are set as
shares of a run, so they fall at the same moment in each arm. Matches use the averaged net of the last iteration, 2,000
deals (each played from both seats) against A of the same seed.

Everything resumes: runs from their own state, matches with --resume. Results: JOB_DIR/results/*.jsonl, report.json.
"""
import argparse
import json
import math
import shutil
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/tools"))
MODE = {"A": 4, "B": 1, "C": 4, "D": 4}
ENV = {"MTG_FORMAT": "set:FDN", "MTG_DECK_MODEL": "{repo}/mtg/data.nosync/human/fdn-deck-model.json",
       "MTG_HUMAN_DECKS": "{repo}/mtg/data.nosync/human/fdn-decks.jsonl"}
OLD = REPO / "mtg/data.nosync/runs/play-steps/nets/i00080.safetensors"


def write(p: Path, x):
    tmp = p.with_name(p.name + ".tmp")
    tmp.write_text(json.dumps(x, indent=1))
    tmp.replace(p)


def step(job: Path, prio: int, name: str, cmd: list, env: dict | None = None, timeout: int | None = None):
    p = job / "queue/cpu" / f"{prio:03d}-{name}.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    write(p, {"name": name, "cmd": [str(c) for c in cmd], "env": {**ENV, **(env or {})}, **({"timeout": timeout} if timeout else {})})


def share(n: int, f: float) -> int:
    return max(1, round(n * f))


def train(job: Path, prio: int, run: str, arm: str, seed: int, iters: int, games: int):
    d = arm == "D"
    args = ["--players", 2, "--games", games * (4 if d else 1), "--iters", iters, "--mode", MODE[arm],
            "--lr", 3e-4, "--lr-final", 3e-5, "--anneal-start", share(iters, 0.6), "--anneal-iters", share(iters, 0.4),
            "--epochs", 1 if d else 3, "--gae", 0.85, "--ent", 0.01, "--critic-dense", 64, "--value-detach",
            "--value-window", 5 if d else 20, "--value-holdout", 0.1, "--avg", share(iters, 0.25), "--past-prob", 0.2,
            "--past-every", share(iters, 1 / 6), "--eval-every", max(1, iters // 3), "--eval-deals", 200, "--eval-vs", "bot:heuristic",
            "--lanes", 64, "--seed", seed, *(["--adv-keep", 0.25] if arm == "C" else [])]
    step(job, prio, run, ["{py}", "mtg/tools/run_step.py", "{repo}/mtg/data.nosync/runs/" + run, "--threads", "{threads}", "--bin", "{bin:mtg-play}", *args],
         {"MTG_FLOOR_QUICK": "2"})


def match(job: Path, prio: int, name: str, a: str, b: str, deals: int, seed: int):
    # The same look-ahead as in training: its bans and forced plays are those of the whole one (none of 36,000 decisions
    # differed), its hints are what the nets learned to read.
    step(job, prio, name, ["{bin:mtg-play}", "arena", "--a", a, "--b", b, "--deals", deals, "--threads", "{threads}", "--seed", seed, "--quiet",
                           "--results", "{run}/results/" + name + ".jsonl", "--resume"], {"MTG_FLOOR_QUICK": "2"})


def make(a):
    job = a.job
    if (job / "config.json").exists():
        sys.exit(f"{job} is there already")
    import trainctl
    (job / "results").mkdir(parents=True)
    cfg = {"games": a.games, "iters": a.iters, "deals": a.deals, "prefix": a.prefix}
    write(job / "arms.json", cfg)
    shutil.copy2(OLD, job / "old.safetensors")
    for i, (arm, n) in enumerate((("A", 8), ("B", 8), ("D", 2))):
        train(job, 10 + i, f"{a.prefix}-pilot{arm.lower()}", arm, 100, n, a.games)
    step(job, 20, "plan", ["{py}", "mtg/tools/model_tests.py", "plan", "{run}"])
    write(job / "config.json", {"kind": "job", "cmd": ["{py}", "mtg/tools/lab_queue.py", "--lane", "cpu", "--dir", "{run}/queue", "--job", "{run}", "--threads", "{threads}"]})
    trainctl.atomic_write(job / "OWNER", trainctl.load_cfg()["name"])
    print(f"{job} is ready: trainctl.py switch {job.name} pc")


def log_rows(run: Path) -> list:
    return [json.loads(line) for line in (run / "log.jsonl").read_text().splitlines()]


def secs_per_1000(run: Path) -> float:
    rows = log_rows(run)
    rows = rows[len(rows) // 2:]
    return 1000 * sum(r["collect_s"] + r["update_s"] for r in rows) / sum(r["games"] for r in rows)


def plan(a):
    job = a.job
    c = json.loads((job / "arms.json").read_text())
    runs = REPO / "mtg/data.nosync/runs"
    s = {arm: secs_per_1000(runs / f"{c['prefix']}-pilot{arm.lower()}") for arm in "ABD"}
    s["C"] = s["A"]
    k = {arm: s["A"] / s[arm] / (4 if arm == "D" else 1) for arm in "ABCD"}
    c["secs_per_1000"], c["iterations"] = s, {arm: max(3, 3 * round(c["iters"] * k[arm] / 3)) for arm in "ABCD"}
    write(job / "arms.json", c)
    net = lambda arm, seed: f"net:{{repo}}/mtg/data.nosync/runs/{c['prefix']}-{arm.lower()}{seed}/nets-avg/i{c['iterations'][arm]:05d}.safetensors"
    for seed in (1, 2):
        p, few = 100 * seed, max(1, c["deals"] // 4)
        for i, arm in enumerate("ABCD"):
            train(job, p + i, f"{c['prefix']}-{arm.lower()}{seed}", arm, seed, c["iterations"][arm], c["games"])
        base = net("A", seed) + "^4"
        for i, arm in enumerate("BCD"):
            match(job, p + 10 + i, f"{arm}-vs-A-s{seed}", f"{net(arm, seed)}^{MODE[arm]}", base, c["deals"], 9500 + seed)
        match(job, p + 20, f"Bfloor-vs-A-s{seed}", net("B", seed) + "^4", base, c["deals"], 9500 + seed)
        for i, arm in enumerate("ABCD"):
            me = f"{net(arm, seed)}^{MODE[arm]}"
            match(job, p + 30 + i, f"{arm}-vs-phase-s{seed}", me, "bot:phase", few, 9600 + seed)
            match(job, p + 40 + i, f"{arm}-vs-old-s{seed}", me, "net:{run}/old.safetensors^4", few, 9700 + seed)
        step(job, p + 50, f"report-s{seed}", ["{py}", "mtg/tools/model_tests.py", "report", "{run}"])
    print(json.dumps(c, indent=1))


def read(p: Path) -> dict | None:
    """Win rate of A's side, its s.e. over deals, and games."""
    if not p.exists():
        return None
    deals: dict = {}
    for line in p.read_text().splitlines():
        r = json.loads(line)
        me, other = r["scores"][r["a_seat"]], r["scores"][1 - r["a_seat"]]
        deals.setdefault(r["deal"], []).append(1.0 if me > other else 0.5 if me == other else 0.0)
    x = [sum(v) / len(v) for v in deals.values()]
    n = len(x)
    if n < 2:
        return None
    m = sum(x) / n
    return {"win": round(m, 4), "se": round(math.sqrt(sum((v - m) ** 2 for v in x) / (n - 1) / n), 4), "deals": n}


def cut_off(run: Path) -> float | None:
    """Share of a run's games stopped by the engine-time limit and scored as draws (the 5 s limit once hit the floor's arms
    far more than arm B: those runs were thrown away)."""
    n = 0
    for p in (run / "notes").glob("i*.jsonl"):
        n += sum('"time_cap"' in line for line in p.read_text(encoding="utf-8", errors="replace").splitlines())
    games = sum(r["games"] for r in log_rows(run))
    return round(n / games, 4) if games else None


def report(a):
    job = a.job
    c = json.loads((job / "arms.json").read_text())
    runs = REPO / "mtg/data.nosync/runs"
    out = {"arms": c, "runs": {}, "matches": {}, "verdicts": {}}
    for seed in (1, 2):
        for arm in "ABCD":
            run = runs / f"{c['prefix']}-{arm.lower()}{seed}"
            if (run / "log.jsonl").exists():
                rows = log_rows(run)
                last = rows[-1]
                out["runs"][run.name] = {"iters": len(rows), "games": sum(r["games"] for r in rows),
                                         "minutes": round(sum(r["collect_s"] + r["update_s"] for r in rows) / 60, 1),
                                         "kinds": last.get("kinds"), "flags": last.get("flags"), "critic_ev_hold": last.get("critic_ev_hold"),
                                         "cut_off": cut_off(run), "worst_parity": max(r["parity_max_abs"] for r in rows)}
    for p in sorted((job / "results").glob("*.jsonl")):
        out["matches"][p.stem] = read(p)
    # The rule set before the start: ahead of A by more than 2 s.e. pooled over the seeds, and in both seeds.
    for arm in ("B", "C", "D", "Bfloor"):
        r = [out["matches"].get(f"{arm}-vs-A-s{s}") for s in (1, 2)]
        if None in r or min(x["deals"] for x in r) < c["deals"]:
            out["verdicts"][arm] = "not finished"
            continue
        win, se = sum(x["win"] for x in r) / 2, math.sqrt(sum(x["se"] ** 2 for x in r)) / 2
        better = win - 0.5 > 2 * se and all(x["win"] > 0.5 for x in r)
        worse = 0.5 - win > 2 * se and all(x["win"] < 0.5 for x in r)
        out["verdicts"][arm] = f"{win:.4f} +- {2 * se:.4f} against A: " + ("better" if better else "worse" if worse else "no clear difference")
    write(job / "report.json", out)
    for k, v in out["runs"].items():
        print(f"{k}: {v['iters']} iterations, {v['games']} games, {v['minutes']} min, {100 * v['cut_off']:.1f}% cut off, worst parity {v['worst_parity']:.1e}")
    for k, v in out["matches"].items():
        print(f"{k:18s} {v}")
    print(json.dumps(out["verdicts"], indent=1))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["make", "plan", "report"])
    ap.add_argument("job", type=Path)
    ap.add_argument("--games", type=int, default=1000)
    ap.add_argument("--iters", type=int, default=60, help="of arm A")
    ap.add_argument("--deals", type=int, default=2000)
    ap.add_argument("--prefix", default="mt")
    a = ap.parse_args()
    a.job = a.job.resolve()
    {"make": make, "plan": plan, "report": report}[a.what](a)
