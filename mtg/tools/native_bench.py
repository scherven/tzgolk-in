#!/usr/bin/env python3
"""Is the game player faster when it is built for this computer's own processor (-C target-cpu=native)?

usage: python mtg/tools/native_bench.py make JOB_DIR      then: python selfplay/tools/trainctl.py start JOB_NAME
       python mtg/tools/native_bench.py run JOB_DIR [--threads N] [--rounds 6] [--deals 120]
       python mtg/tools/native_bench.py report JOB_DIR

Builds mtg-play twice from the same sources, the normal way and for this processor (in its own folder, so the normal
build stays as it is), then lets both play the same games in turn: the floor in quick mode, as in training, the old net
i00080 sampling for both sides. Needs the computer to itself. Every timed round is saved (rounds.jsonl): a stopped run
goes on where it was.

Rule, set before the first run: use the tuned build if every game is the same and it takes at least 3% less time, with
the whole 95% interval on the faster side.
"""
import argparse
import json
import math
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXE = "mtg-play" + (".exe" if os.name == "nt" else "")
DATA = REPO / "mtg/data.nosync"
NETS = (DATA / "runs/model-tests/old.safetensors", DATA / "runs/play-steps/nets/i00080.safetensors")
T95 = {2: 12.71, 3: 4.30, 4: 3.18, 5: 2.78, 6: 2.57, 7: 2.45, 8: 2.36}


def build(job: Path):
    """Both programs, from the same commit."""
    (job / "bin").mkdir(parents=True, exist_ok=True)
    for kind in ("normal", "native"):
        dest = job / "bin" / f"{kind}-{EXE}"
        if dest.exists():
            continue
        cmd, env = ["cargo", "build", "--release", "-p", "mtg-ai", "--bin", "mtg-play"], dict(os.environ)
        folder = REPO / "mtg/target.nosync"
        if kind == "native":
            folder = folder / "native"
            cmd += ["--target-dir", str(folder)]
            env["RUSTFLAGS"] = "-Ctarget-cpu=native"
        print(f"{time.strftime('%T')} building {kind}", flush=True)
        t = time.time()
        subprocess.run(cmd, cwd=REPO / "mtg", env=env, check=True)
        tmp = dest.with_name(dest.name + ".tmp")
        shutil.copy2(folder / "release" / EXE, tmp)
        os.replace(tmp, dest)
        print(f"  {time.time() - t:.0f} s", flush=True)


def play(job: Path, kind: str, seed: int, a) -> dict:
    out = job / f"games-{kind}-{seed}.jsonl"
    out.unlink(missing_ok=True)
    net = next(p for p in NETS if p.exists())
    spec = f"net:{net}^4@1"
    env = {**os.environ, "MTG_FORMAT": "set:FDN", "MTG_FLOOR_QUICK": "2", "MTG_DECK_MODEL": str(DATA / "human/fdn-deck-model.json"),
           "MTG_HUMAN_DECKS": str(DATA / "human/fdn-decks.jsonl")}
    t = time.time()
    subprocess.run([str(job / "bin" / f"{kind}-{EXE}"), "arena", "--a", spec, "--b", spec, "--deals", str(a.deals), "--threads", str(a.threads),
                    "--seed", str(seed), "--quiet", "--results", str(out)], env=env, check=True, stdout=subprocess.DEVNULL)
    return {"secs": round(time.time() - t, 2), "games": sorted(out.read_text().splitlines())}


def run(job: Path, a):
    build(job)
    log = job / "rounds.jsonl"
    done = {json.loads(line)["round"] for line in log.read_text().splitlines()} if log.exists() else set()
    if not done:
        play(job, "normal", 1, a)  # warm-up, not counted
    for r in range(a.rounds):
        if r in done:
            continue
        order = ("normal", "native") if r % 2 == 0 else ("native", "normal")
        x = {k: play(job, k, 7000 + r, a) for k in order}
        row = {"round": r, "first": order[0], "games": len(x["normal"]["games"]), "same": x["normal"]["games"] == x["native"]["games"],
               "normal": x["normal"]["secs"], "native": x["native"]["secs"]}
        with open(log, "a") as f:
            f.write(json.dumps(row) + "\n")
        print(row, flush=True)
    report(job)


def report(job: Path):
    rows = [json.loads(line) for line in (job / "rounds.jsonl").read_text().splitlines()]
    x = [math.log(r["native"] / r["normal"]) for r in rows]
    n, m = len(x), sum(x) / len(x)
    half = T95.get(n, 2.1) * math.sqrt(sum((v - m) ** 2 for v in x) / (n - 1) / n) if n > 1 else float("inf")
    lo, mid, hi = (math.exp(v) for v in (m - half, m, m + half))
    same = all(r["same"] for r in rows)
    out = {"rounds": n, "games_a_round": rows[0]["games"], "same_games": same, "time_native_over_normal": [round(v, 4) for v in (lo, mid, hi)],
           "games_per_s": {k: round(sum(r["games"] for r in rows) / sum(r[k] for r in rows), 2) for k in ("normal", "native")},
           "verdict": "use the tuned build" if same and mid <= 0.97 and hi < 1 else "keep the normal build"}
    (job / "report.json").write_text(json.dumps(out, indent=1))
    print(json.dumps(out, indent=1))


def make(job: Path):
    sys.path.insert(0, str(REPO / "selfplay/tools"))
    import trainctl
    if (job / "config.json").exists():
        sys.exit(f"{job} is there already")
    job.mkdir(parents=True, exist_ok=True)
    (job / "config.json").write_text(json.dumps({"kind": "job", "cmd": ["{py}", "mtg/tools/native_bench.py", "run", "{run}", "--threads", "{threads}"]}, indent=1))
    trainctl.atomic_write(job / "OWNER", trainctl.load_cfg()["name"])
    print(f"start it with: trainctl.py start {job.name}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["make", "run", "report"])
    ap.add_argument("job", type=Path)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--rounds", type=int, default=6)
    ap.add_argument("--deals", type=int, default=120)
    a = ap.parse_args()
    a.job = a.job.resolve()
    {"make": make, "run": lambda j: run(j, a), "report": report}[a.what](a.job)
