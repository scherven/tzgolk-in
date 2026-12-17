#!/usr/bin/env python3
"""A/B test training variants on real ppo.py iterations (macOS, Linux, Windows).

    python mtg/tools/ab.py --variant old SELFPLAY_HOST_GATHER=1 --variant new \\
        [--layers draft build play] [--repeats 2] [--iters 3] [--games 1000] \\
        [--threads N] [--device cuda] [--profile-phases]

A variant is a name and any number of KEY=VALUE settings:
- environment variables for ppo.py and the game binary (e.g.
  SELFPLAY_HOST_GATHER=1, MTG_MAX_GAME_SECS=10);
- PY=DIR: run DIR/selfplay/train/ppo.py (another checkout or git worktree,
  e.g. a colleague's efficiency branch) instead of this one's;
- BIN=DIR: take the game binaries from DIR (e.g. a target-cpu=native build)
  instead of mtg/target.nosync/<profile>;
- ARGS="...": extra ppo.py arguments for this variant only.

Runs alternate variant by variant within each repeat (A B A B ...), so drift
in the machine's speed (heat, other programs) falls on every variant alike.
Each run is a fresh scratch run with the same seed: the first iteration
plays the same games from the same weights, so a variant that changes only
speed must reproduce variant 1's iteration-1 losses (checked and reported).
The first iteration is warm-up and left out of the timings when there are
more. Updates are timed whole (PPO_BENCH_MINIBATCHES is cleared unless
--update-minibatches is given).

Writes mtg/data.nosync/bench/<host>-ab-<time>.json. --profile-phases sets
PPO_PROFILE=1 and reports where the update's time goes (load, old_logp, gae,
train, save, stats); the device syncs it adds cost a little time themselves.
"""
from __future__ import annotations

import argparse
import json
import os
import shlex
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

MTG = Path(__file__).resolve().parents[1]
REPO = MTG.parent
EXE = ".exe" if os.name == "nt" else ""
PLAYERS = {"draft": 8, "build": 1, "play": 2}
LOSSES = ("pl", "vl", "pvl", "kl", "ent")


def parse_variant(words: list[str]) -> dict:
    v = {"name": words[0], "env": {}, "py": None, "bin": None, "args": []}
    for w in words[1:]:
        if "=" not in w:
            sys.exit(f"variant {words[0]}: expected KEY=VALUE, got {w!r}")
        k, val = w.split("=", 1)
        if k == "PY":
            v["py"] = Path(val)
        elif k == "BIN":
            v["bin"] = Path(val)
        elif k == "ARGS":
            v["args"] = shlex.split(val)
        else:
            v["env"][k] = val
    return v


def base_env(fmt: str) -> dict:
    """MTG_FORMAT and the format's human data, as bench.py sets them."""
    env = dict(os.environ)
    env["MTG_FORMAT"] = fmt
    code = fmt.split(":")[-1].lower()
    human = MTG / "data.nosync" / "human"
    for k, f in (("MTG_HUMAN_DECKS", f"{code}-decks.jsonl"), ("MTG_HUMAN_POOLS", f"{code}-pools.jsonl"),
                 ("MTG_DECK_MODEL", f"{code}-deck-model.json")):
        if k not in env and (human / f).exists():
            env[k] = str(human / f)
    return env


def run_once(v: dict, layer: str, a, env0: dict) -> dict:
    ppo = (v["py"] or REPO) / "selfplay" / "train" / "ppo.py"
    bin_dir = v["bin"] or MTG / "target.nosync" / a.profile
    b = bin_dir / f"mtg-{layer}{EXE}"
    if not ppo.exists() or not b.exists():
        return {"error": f"missing {ppo if not ppo.exists() else b}"}
    rd = Path(tempfile.mkdtemp(prefix=f"mtg-ab-{layer}-{v['name']}-"))
    cmd = [sys.executable, str(ppo), "--bin", str(b), "--run", str(rd), "--players", str(PLAYERS[layer]),
           "--games", str(a.games), "--iters", str(a.iters), "--threads", str(a.threads), "--device", a.device,
           "--eval-every", "100000", "--seed", str(a.seed), *a.ppo_args, *v["args"]]
    env = {**env0, **v["env"]}
    env.pop("PPO_BENCH_MINIBATCHES", None)
    if a.update_minibatches:
        env["PPO_BENCH_MINIBATCHES"] = str(a.update_minibatches)
    if a.profile_phases:
        env["PPO_PROFILE"] = "1"
    t = time.time()
    r = subprocess.run(cmd, env=env, capture_output=True, text=True)
    log = rd / "log.jsonl"
    rows = [json.loads(x) for x in log.read_text().splitlines()] if log.exists() else []
    shutil.rmtree(rd, ignore_errors=True)
    if r.returncode != 0 or not rows:
        return {"error": f"ppo exit {r.returncode}: {(r.stdout + r.stderr)[-1500:]}"}
    timed = rows[1:] if len(rows) > 1 else rows
    mean = lambda k: statistics.fmean(x[k] for x in timed)
    out = {"collect_s": mean("collect_s"), "update_s": mean("update_s"), "wall_s": round(time.time() - t, 1),
           "parity": max(x.get("parity_max_abs", 0.0) for x in rows),
           "iter1": {k: rows[0].get(k) for k in (*LOSSES, "games", "records")}}
    out["iters_per_hour"] = 3600 / max(1e-9, out["collect_s"] + out["update_s"])
    if a.profile_phases:
        keys = list(dict.fromkeys(k for x in timed for k in x.get("phases", {})))  # in the order they ran
        out["phases"] = {k: statistics.fmean(x.get("phases", {}).get(k, 0.0) for x in timed) for k in keys}
    return out


def same_iter1(x: dict, y: dict, rel: float) -> bool:
    for k, a_ in x.items():
        b_ = y.get(k)
        if a_ is None or b_ is None:
            continue
        if k in ("games", "records"):
            if a_ != b_:
                return False
        elif abs(a_ - b_) > rel * max(abs(a_), abs(b_), 1e-6):
            return False
    return True


def spread(xs: list[float]) -> str:
    return f"{min(xs):.2f}-{max(xs):.2f}" if len(xs) > 1 else ""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--variant", nargs="+", action="append", required=True, metavar=("NAME", "KEY=VALUE"),
                    help="a variant: name, then KEY=VALUE settings (env vars, PY=, BIN=, ARGS=); give two or more")
    ap.add_argument("--layers", nargs="+", default=["draft", "build", "play"], choices=list(PLAYERS))
    ap.add_argument("--repeats", type=int, default=2, help="runs per variant and layer, alternating")
    ap.add_argument("--iters", type=int, default=3, help="iterations per run (the first is warm-up when > 1)")
    ap.add_argument("--games", type=int, default=1000)
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--device", default="cuda" if shutil.which("nvidia-smi") else ("mps" if sys.platform == "darwin" else "cpu"))
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--format", default="set:FDN")
    ap.add_argument("--profile", default="release", help="cargo profile of the default binaries")
    ap.add_argument("--update-minibatches", type=int, default=0,
                    help="time updates on this many minibatches, scaled up (default 0: whole updates)")
    ap.add_argument("--profile-phases", action="store_true", help="PPO_PROFILE=1: report the update's phases")
    ap.add_argument("--rel-tol", type=float, default=1e-4, help="iteration-1 losses count as equal within this")
    ap.add_argument("--ppo-args", default="", help="extra ppo.py arguments for every variant")
    a = ap.parse_args()
    a.ppo_args = shlex.split(a.ppo_args)
    variants = [parse_variant(w) for w in a.variant]
    if len(variants) < 2:
        sys.exit("give at least two --variant")
    if len({v["name"] for v in variants}) != len(variants):
        sys.exit("variant names must differ")

    env0 = base_env(a.format)
    host = os.environ.get("TRAINCTL_MACHINE") or socket.gethostname()
    print(f"{host}: {len(variants)} variants x {a.repeats} repeats x {a.layers}, {a.games} games x {a.iters} iterations, "
          f"{a.threads} threads, {a.device}", flush=True)
    results: dict = {v["name"]: {layer: [] for layer in a.layers} for v in variants}
    for layer in a.layers:
        for rep in range(a.repeats):
            for v in variants:
                r = run_once(v, layer, a, env0)
                results[v["name"]][layer].append(r)
                if "error" in r:
                    print(f"{layer:5} {v['name']:12} #{rep + 1}: FAILED {r['error']}", flush=True)
                    continue
                ph = "  " + " ".join(f"{k} {s:.2f}" for k, s in r["phases"].items()) if "phases" in r else ""
                print(f"{layer:5} {v['name']:12} #{rep + 1}: collect {r['collect_s']:.1f}s  update {r['update_s']:.2f}s  "
                      f"-> {r['iters_per_hour']:.1f} it/h  parity {r['parity']:.1e}{ph}", flush=True)

    print("\nsummary (mean over repeats; range in brackets)")
    print(f"{'layer':5} {'variant':12} {'collect s':>14} {'update s':>14} {'it/h':>16} {'vs ' + variants[0]['name']:>10}  iteration-1 losses")
    summary: dict = {}
    for layer in a.layers:
        ref = [r for r in results[variants[0]["name"]][layer] if "error" not in r]
        ref_ith = statistics.fmean(r["iters_per_hour"] for r in ref) if ref else None
        for v in variants:
            ok = [r for r in results[v["name"]][layer] if "error" not in r]
            if not ok:
                print(f"{layer:5} {v['name']:12} (every run failed)")
                continue
            c, u, i = ([r[k] for r in ok] for k in ("collect_s", "update_s", "iters_per_hour"))
            ith = statistics.fmean(i)
            same = all(same_iter1(ref[0]["iter1"], r["iter1"], a.rel_tol) for r in ok) if ref else None
            gain = f"{(ith / ref_ith - 1) * 100:+.1f}%" if ref_ith else ""
            print(f"{layer:5} {v['name']:12} {statistics.fmean(c):6.1f} [{spread(c):>7}] {statistics.fmean(u):6.2f} [{spread(u):>7}] "
                  f"{ith:7.1f} [{spread(i):>7}] {gain:>10}  {'same' if same else 'DIFFERENT' if same is not None else '-'}")
            summary.setdefault(layer, {})[v["name"]] = {"collect_s": statistics.fmean(c), "update_s": statistics.fmean(u),
                                                        "iters_per_hour": ith, "vs_first": gain, "iter1_same": same}
    out = MTG / "data.nosync" / "bench" / f"{host}-ab-{time.strftime('%Y%m%d-%H%M%S')}.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps({"host": host, "args": {k: (str(x) if isinstance(x, Path) else x) for k, x in vars(a).items() if k != "variant"},
                               "variants": [{**v, "py": str(v["py"]) if v["py"] else None, "bin": str(v["bin"]) if v["bin"] else None}
                                            for v in variants],
                               "summary": summary, "runs": results}, indent=1))
    print(f"\nwrote {out}")


if __name__ == "__main__":
    main()
