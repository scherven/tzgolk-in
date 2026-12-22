#!/usr/bin/env python3
"""The small training tests for "the model" (mtg/MODEL_TRAINING_PLAN.md, step 2), as one queue that moves to the PC.

usage: python3.12 mtg/tools/model_tests.py make JOB_DIR --engine antikythera|phase --prefix NEW [--games 1000 --iters 60 --deals 2000]
       python3.12 mtg/tools/model_tests.py programs JOB_DIR PROGRAM ...   (the queue's first step)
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

Which engine plays what: all training, and the matches between arms, run on --engine (aky-play is Antikythera's program,
mtg-play is phase's). Matches against phase's AI and the old net are always played in phase, whatever the arms train on:
phase's AI exists only there, and the old net's earlier results are from there. A net sees the floor's hints there as in its
training: from the whole look-ahead if it learned on aky-play, which knows no other, from the quick one (MTG_FLOOR_QUICK=2) if it
learned on mtg-play. The report names the engine of every match;
never compare win rates across the two. `programs` stops the plan unless both programs read positions and number moves alike.

Everything resumes: runs from their own state, matches with --resume. Results: JOB_DIR/results/*.jsonl, report.json.
"""
import argparse
import collections
import json
import math
import shutil
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "selfplay/tools"))
import trainctl  # noqa: E402

PLAYS = {e: p for p, e in trainctl.ENGINES.items() if p.endswith("-play")}  # {"phase": "mtg-play", "antikythera": "aky-play"}
MODE = {"A": 4, "B": 1, "C": 4, "D": 4}
ENV = {"MTG_FORMAT": "set:FDN", "MTG_DECK_MODEL": "{repo}/mtg/data.nosync/human/fdn-deck-model.json",
       "MTG_HUMAN_DECKS": "{repo}/mtg/data.nosync/human/fdn-decks.jsonl"}
QUICK = {"phase": "2", "antikythera": "0"}  # MTG_FLOOR_QUICK, by the engine the arms train on (aky-play ignores it: always 0)
CUT = ("stuck", "rejected", "panic")  # notes of games stopped by something else than a limit (those end in _cap)
RUNS = REPO / "mtg/data.nosync/runs"
OLD = RUNS / "play-steps/nets/i00080.safetensors"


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


def train(job: Path, prio: int, run: str, arm: str, seed: int, iters: int, games: int, engine: str):
    d = arm == "D"
    args = ["--players", 2, "--games", games * (4 if d else 1), "--iters", iters, "--mode", MODE[arm],
            "--lr", 3e-4, "--lr-final", 3e-5, "--anneal-start", share(iters, 0.6), "--anneal-iters", share(iters, 0.4),
            "--epochs", 1 if d else 3, "--gae", 0.85, "--ent", 0.01, "--critic-dense", 64, "--value-detach",
            "--value-window", 5 if d else 20, "--value-holdout", 0.1, "--avg", share(iters, 0.25), "--past-prob", 0.2,
            "--past-every", share(iters, 1 / 6), "--eval-every", max(1, iters // 3), "--eval-deals", 200, "--eval-vs", "bot:heuristic",
            "--lanes", 64, "--seed", seed, *(["--adv-keep", 0.25] if arm == "C" else [])]
    step(job, prio, run, ["{py}", "mtg/tools/run_step.py", "{repo}/mtg/data.nosync/runs/" + run, "--threads", "{threads}", "--bin", "{bin:" + PLAYS[engine] + "}", *args],
         {"MTG_FLOOR_QUICK": QUICK[engine]})


def match(job: Path, prio: int, name: str, a: str, b: str, deals: int, seed: int, engine: str, trained: str):
    # The same look-ahead as in training on TRAINED, whatever ENGINE plays the match. The quick one has the bans and forced plays
    # of the whole one (none of 36,000 decisions differed), but reads the hints more roughly, and those the nets learned to read.
    step(job, prio, name, ["{bin:" + PLAYS[engine] + "}", "arena", "--a", a, "--b", b, "--deals", deals, "--threads", "{threads}", "--seed", seed, "--quiet",
                           "--results", "{run}/results/" + name + ".jsonl", "--resume"], {"MTG_FLOOR_QUICK": QUICK[trained]})


def make(a):
    job = a.job
    if (job / "config.json").exists():
        sys.exit(f"{job} is there already")
    if not a.engine or not a.prefix:
        sys.exit("make wants --engine and --prefix")
    used = sorted(p.name for p in RUNS.glob(f"{a.prefix}-*") if (p / "config.json").exists())
    if used:  # a run of the same name would be taken up again instead of starting
        sys.exit(f"runs named {a.prefix}-* are there already ({', '.join(used[:4])}): pick another --prefix")
    (job / "results").mkdir(parents=True)
    cfg = {"engine": a.engine, "games": a.games, "iters": a.iters, "deals": a.deals, "prefix": a.prefix, "made": time.time()}
    write(job / "arms.json", cfg)
    shutil.copy2(OLD, job / "old.safetensors")
    # Named first, so that both programs are pinned before anything is trained, and a switch finds out if one isn't built there.
    step(job, 5, "programs", ["{py}", "mtg/tools/model_tests.py", "programs", "{run}", *("{bin:" + PLAYS[e] + "}" for e in dict.fromkeys((a.engine, "phase")))])
    for i, (arm, n) in enumerate((("A", 8), ("B", 8), ("D", 2))):
        train(job, 10 + i, f"{a.prefix}-pilot{arm.lower()}", arm, 100, n, a.games, a.engine)
    step(job, 20, "plan", ["{py}", "mtg/tools/model_tests.py", "plan", "{run}"])
    write(job / "config.json", {"kind": "job", "cmd": ["{py}", "mtg/tools/lab_queue.py", "--lane", "cpu", "--dir", "{run}/queue", "--job", "{run}", "--threads", "{threads}"]})
    trainctl.atomic_write(job / "OWNER", trainctl.load_cfg()["name"])
    print(f"{job} is ready: trainctl.py switch {job.name} pc")


def programs(a):
    """Do the programs of this job agree on what a net reads and answers? Then a net trained on one plays on the other.
    Also the first look at the computer that will play: `make` saw only the runs on its own."""
    c = json.loads((a.job / "arms.json").read_text())
    if c.get("prefix") and c.get("made"):
        old = sorted(p.parent.name for p in RUNS.glob(f"{c['prefix']}-*/config.json") if json.loads(p.read_text()).get("first_start", 0) < c["made"])
        if old:  # run_step.py would go on with them
            sys.exit(f"this computer has older runs named {c['prefix']}-* ({', '.join(old[:4])}): make the job again with another --prefix")
    spec = {}
    for p in a.program:
        r = subprocess.run([p, "spec"], capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"{p} spec: {r.stderr.strip()[-600:]}")
        spec[trainctl.program({"bin": p})] = json.loads(r.stdout)
    own = ("rules_version", "sources")
    names = list(spec)
    want = [PLAYS[e] for e in dict.fromkeys((engine_of(a.job), "phase"))]
    if sorted(names) != sorted(want):
        sys.exit(f"this job plays with {', '.join(want)}, not {', '.join(names)}")
    for p in a.program:
        if why := trainctl.behind(Path(p)):
            sys.exit(f"{p} isn't what the checkouts here would give now: {why}. Build, delete that copy and start again")
    for n in names[1:]:
        x, y = spec[names[0]], spec[n]
        bad = [k for k in {**x, **y} if k not in own and x.get(k) != y.get(k)]
        if bad:
            sys.exit(f"{names[0]} and {n} differ in {', '.join(sorted(bad))}: their nets are not interchangeable")
        if x["rules_version"] == y["rules_version"]:
            sys.exit(f"{names[0]} and {n} have the same rules_version ({x['rules_version']}): nothing would stop one run from mixing them")
    write(a.job / "programs.json", {n: {k: s.get(k) for k in own} for n, s in spec.items()})
    print((a.job / "programs.json").read_text())


def engine_of(job: Path) -> str:
    """Jobs made before there was a choice were all played in phase."""
    return json.loads((job / "arms.json").read_text()).get("engine", "phase")


def log_rows(run: Path) -> list:
    return [json.loads(line) for line in (run / "log.jsonl").read_text().splitlines()]


def secs_per_1000(run: Path) -> float:
    rows = log_rows(run)
    rows = rows[len(rows) // 2:]
    return 1000 * sum(r["collect_s"] + r["update_s"] for r in rows) / sum(r["games"] for r in rows)


def plan(a):
    job = a.job
    c = json.loads((job / "arms.json").read_text())
    engine, runs = engine_of(job), RUNS
    if not (job / "programs.json").exists():
        sys.exit("the step `programs` hasn't passed: see its log")
    for arm in "ABD":
        name = trainctl.program(json.loads((runs / f"{c['prefix']}-pilot{arm.lower()}/config.json").read_text()))
        if name != PLAYS[engine]:
            sys.exit(f"the pilot of arm {arm} was played by {name}, not {PLAYS[engine]}")
    s = {arm: secs_per_1000(runs / f"{c['prefix']}-pilot{arm.lower()}") for arm in "ABD"}
    s["C"] = s["A"]
    k = {arm: s["A"] / s[arm] / (4 if arm == "D" else 1) for arm in "ABCD"}
    c["secs_per_1000"], c["iterations"] = s, {arm: max(3, 3 * round(c["iters"] * k[arm] / 3)) for arm in "ABCD"}
    on = c["played_on"] = {}  # the engine of each match

    def play(prio, name, me, other, deals, seed, where):
        on[name] = where
        match(job, prio, name, me, other, deals, seed, where, engine)
    net = lambda arm, seed: f"net:{{repo}}/mtg/data.nosync/runs/{c['prefix']}-{arm.lower()}{seed}/nets-avg/i{c['iterations'][arm]:05d}.safetensors"
    for seed in (1, 2):
        p, few = 100 * seed, max(1, c["deals"] // 4)
        for i, arm in enumerate("ABCD"):
            train(job, p + i, f"{c['prefix']}-{arm.lower()}{seed}", arm, seed, c["iterations"][arm], c["games"], engine)
        base = net("A", seed) + "^4"
        for i, arm in enumerate("BCD"):
            play(p + 10 + i, f"{arm}-vs-A-s{seed}", f"{net(arm, seed)}^{MODE[arm]}", base, c["deals"], 9500 + seed, engine)
        play(p + 20, f"Bfloor-vs-A-s{seed}", net("B", seed) + "^4", base, c["deals"], 9500 + seed, engine)
        for i, arm in enumerate("ABCD"):
            me = f"{net(arm, seed)}^{MODE[arm]}"
            play(p + 30 + i, f"{arm}-vs-phase-s{seed}", me, "bot:phase", few, 9600 + seed, "phase")
            play(p + 40 + i, f"{arm}-vs-old-s{seed}", me, "net:{run}/old.safetensors^4", few, 9700 + seed, "phase")
        step(job, p + 50, f"report-s{seed}", ["{py}", "mtg/tools/model_tests.py", "report", "{run}"])
    write(job / "arms.json", c)
    print(json.dumps(c, indent=1))


def read(p: Path) -> dict | None:
    """Win rate of A's side, its s.e. over deals, and the share of games drawn: nearly all of those were cut off."""
    if not p.exists():
        return None
    deals: dict = {}
    drawn = games = 0
    for line in p.read_text().splitlines():
        r = json.loads(line)
        me, other = r["scores"][r["a_seat"]], r["scores"][1 - r["a_seat"]]
        deals.setdefault(r["deal"], []).append(1.0 if me > other else 0.5 if me == other else 0.0)
        drawn, games = drawn + (me == other), games + 1
    x = [sum(v) / len(v) for v in deals.values()]
    n = len(x)
    if n < 2:
        return None
    m = sum(x) / n
    return {"win": round(m, 4), "se": round(math.sqrt(sum((v - m) ** 2 for v in x) / (n - 1) / n), 4), "deals": n, "drawn": round(drawn / games, 4)}


def notes(run: Path) -> dict:
    """What the game programs wrote down during a run, by kind."""
    kinds = collections.Counter()
    for p in (run / "notes").glob("i*.jsonl"):
        for line in p.read_text(encoding="utf-8", errors="replace").splitlines():
            try:
                kinds[json.loads(line).get("kind") or "refusal"] += 1  # phase's refused moves carry no kind
            except ValueError:
                kinds["unreadable"] += 1
    return dict(kinds)


def cut_off(run: Path) -> float | None:
    """Share of a run's games that were stopped and scored as draws (phase's 5 s limit once hit the floor's arms far more
    than arm B: those runs were thrown away). Both programs leave one note for such a game: a limit's ends in _cap, the
    others are in CUT. (phase wrote none for stuck, rejected and decision_cap before 2026-12-22 17:30.)"""
    n = sum(v for k, v in notes(run).items() if k.endswith("_cap") or k in CUT)
    games = sum(r["games"] for r in log_rows(run))
    return round(n / games, 4) if games else None


def report(a):
    job = a.job
    c = json.loads((job / "arms.json").read_text())
    runs, engine = RUNS, engine_of(job)
    out = {"engine": engine, "arms": c, "runs": {}, "matches": {}, "verdicts": {}}
    for seed in (1, 2):
        for arm in "ABCD":
            run = runs / f"{c['prefix']}-{arm.lower()}{seed}"
            if (run / "log.jsonl").exists():
                rows = log_rows(run)
                last = rows[-1]
                name = trainctl.program(json.loads((run / "config.json").read_text()))
                if name != PLAYS[engine]:
                    sys.exit(f"{run.name} was played by {name}, but this job is on {engine}: its results can't be used here")
                out["runs"][run.name] = {"program": name, "iters": len(rows), "games": sum(r["games"] for r in rows),
                                         "minutes": round(sum(r["collect_s"] + r["update_s"] for r in rows) / 60, 1),
                                         "kinds": last.get("kinds"), "flags": last.get("flags"), "critic_ev_hold": last.get("critic_ev_hold"),
                                         "cut_off": cut_off(run), "notes": notes(run), "worst_parity": max(r["parity_max_abs"] for r in rows)}
    for p in sorted((job / "results").glob("*.jsonl")):
        m = read(p)
        out["matches"][p.stem] = m and {**m, "engine": c.get("played_on", {}).get(p.stem, "phase" if engine == "phase" else "unknown")}
    # The rule set before the start: ahead of A by more than 2 s.e. pooled over the seeds, and in both seeds.
    for arm in ("B", "C", "D", "Bfloor"):
        r = [out["matches"].get(f"{arm}-vs-A-s{s}") for s in (1, 2)]
        if None in r or min(x["deals"] for x in r) < c["deals"]:
            out["verdicts"][arm] = "not finished"
            continue
        win, se = sum(x["win"] for x in r) / 2, math.sqrt(sum(x["se"] ** 2 for x in r)) / 2
        better = win - 0.5 > 2 * se and all(x["win"] > 0.5 for x in r)
        worse = 0.5 - win > 2 * se and all(x["win"] < 0.5 for x in r)
        out["verdicts"][arm] = f"{win:.4f} +- {2 * se:.4f} against A, on {engine}: " + ("better" if better else "worse" if worse else "no clear difference")
        # How many games never got to an end belongs next to every verdict: it can differ between arms.
        cut = {x: [v["cut_off"] for s in (1, 2) if (v := out["runs"].get(f"{c['prefix']}-{x.lower()}{s}"))] for x in (arm[0], "A")}
        out["verdicts"][arm] += (" (cut off in training: " + ", ".join(f"{x} {100 * sum(v) / len(v):.1f}%" for x, v in cut.items() if v and None not in v)
                                 + f"; drawn in these matches: {100 * sum(x['drawn'] for x in r) / 2:.1f}%)")
    write(job / "report.json", out)
    print(f"trained on {engine}")
    for k, v in out["runs"].items():
        print(f"{k}: {v['iters']} iterations, {v['games']} games, {v['minutes']} min, {100 * v['cut_off']:.1f}% cut off, worst parity {v['worst_parity']:.1e}, notes {v['notes']}")
    for k, v in out["matches"].items():
        print(f"{k:18s} {v}")
    print(json.dumps(out["verdicts"], indent=1))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["make", "programs", "plan", "report"])
    ap.add_argument("job", type=Path)
    ap.add_argument("program", nargs="*", help="for `programs`: the pinned copies")
    ap.add_argument("--engine", choices=sorted(PLAYS), help="for `make`: the rules engine the arms train and meet on")
    ap.add_argument("--games", type=int, default=1000)
    ap.add_argument("--iters", type=int, default=60, help="of arm A")
    ap.add_argument("--deals", type=int, default=2000)
    ap.add_argument("--prefix", help="for `make`: the runs are called PREFIX-a1 and so on; one that was never used")
    a = ap.parse_args()
    a.job = a.job.resolve()
    {"make": make, "programs": programs, "plan": plan, "report": report}[a.what](a)
