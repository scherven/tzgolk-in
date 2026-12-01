#!/usr/bin/env python3
"""The fixed evaluation panel (IMPROVEMENT-PLAN.md §2-3): test-set losses of a
trained model plus raw-policy arenas of its exported net.

    python tools/panel.py --pt WORK/final.pt --net WORK/genXXXX.safetensors --test-dir DIR
        --out WORK/panel.json [--prev-net PREV.safetensors] [--blocks 2000]
        [--threads N] [--seed 5] [--test-games 0] [--players 4] [--sets all]

Writes OUT (atomically) as
    {"test": {"policy_ce","value_ce","value_ce_uniform","score_mse","policy_acc","games","records",...} | null,
     "vs_random": {arena summary of policy:NET vs random, "utility_mean", "utility_ci95"} | null,
     "vs_prev":   {same for policy:NET vs policy:PREV} | null,
     "provenance": {...}, "args": {...}}

- test: every record of --test-dir (or --test-games games picked by uid hash)
  through the PyTorch model in --pt (needs --pt and --test-dir).
- arenas: only with --net. `target/release/arena` with fixed seeds; the game
  rows go to OUT's stem + .vs_random.jsonl / .vs_prev.jsonl, which the arena
  resumes from, so an interrupted panel picks up where it stopped (Ctrl-C:
  the arena finishes the games in flight). Utility per seat is
  0.7*win_share + 0.3*softmax(score/8) (the training target, beta 0.3,
  temp 8); utility_mean is the mean over complete blocks of the candidate's
  per-block mean, utility_ci95 = 1.96*sd/sqrt(blocks).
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
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "train"))
from explog import provenance  # noqa: E402

ARENA = ROOT / "target" / "release" / "arena"


def write_json(path: Path, obj):
    tmp = path.with_name(path.name + f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(obj, indent=1, default=str))
    with open(tmp, "rb") as f:
        os.fsync(f.fileno())
    os.replace(tmp, path)


def utility(scores: list, win: list, seat: int, beta: float = 0.3, temp: float = 8.0) -> float:
    m = max(scores)
    e = [math.exp((s - m) / temp) for s in scores]
    return (1 - beta) * win[seat] + beta * e[seat] / sum(e)


def block_utility(rows: list, players: int, beta: float = 0.3, temp: float = 8.0) -> dict:
    """Per-block mean utility of the candidate over complete blocks."""
    per: dict[int, dict[int, float]] = {}
    for r in rows:
        if "scores" not in r:
            continue
        per.setdefault(int(r["block"]), {})[int(r["seat"])] = utility(r["scores"], r["win"], int(r["seat"]), beta, temp)
    vals = [sum(v.values()) / len(v) for v in per.values() if len(v) == players]
    n = len(vals)
    if n == 0:
        return {"utility_mean": None, "utility_ci95": None, "utility_blocks": 0}
    mean = sum(vals) / n
    sd = math.sqrt(sum((x - mean) ** 2 for x in vals) / (n - 1)) if n > 1 else float("nan")
    return {"utility_mean": mean, "utility_ci95": 1.96 * sd / math.sqrt(n) if n > 1 else None, "utility_blocks": n}


def arena(cand: str, base: str, out: Path, a) -> dict:
    cmd = [str(ARENA), "--candidate", cand, "--baseline", base, "--blocks", str(a.blocks), "--sets", a.sets,
           "--players", str(a.players), "--threads", str(a.threads), "--seed", str(a.seed), "--out", str(out)]
    print("panel: " + " ".join(cmd), flush=True)
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True)
    try:
        stdout, _ = p.communicate()
    except KeyboardInterrupt:
        p.wait()  # the arena got the same SIGINT; it finishes the games in flight
        raise
    if p.returncode != 0:
        raise SystemExit(f"panel: arena exited {p.returncode}")
    try:
        summary = json.loads(stdout)
    except ValueError:
        summary = json.loads(out.with_suffix(".summary.json").read_text())
    rows = []
    for line in out.read_text().splitlines():
        try:
            v = json.loads(line)
        except ValueError:
            continue
        if v.get("candidate") == cand and v.get("baseline") == base and int(v.get("block", -1)) < a.blocks:
            rows.append(v)
    summary.update(block_utility(rows, a.players))
    summary["cmd"] = cmd
    summary["rows_file"] = str(out)
    return summary


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--pt", default=None, help="final.pt for the test-set losses")
    ap.add_argument("--net", default=None, help="exported safetensors for the arenas")
    ap.add_argument("--test-dir", nargs="+", default=None)
    ap.add_argument("--test-games", type=int, default=0, help="0: every test game")
    ap.add_argument("--out", required=True)
    ap.add_argument("--prev-net", default=None)
    ap.add_argument("--blocks", type=int, default=2000)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--seed", type=int, default=5)
    ap.add_argument("--players", type=int, default=4)
    ap.add_argument("--sets", default="all")
    ap.add_argument("--beta", type=float, default=0.3)
    ap.add_argument("--temp", type=float, default=8.0)
    a = ap.parse_args()
    out = Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    stem = out.with_suffix("")
    res = {"test": None, "vs_random": None, "vs_prev": None}
    # Reuse finished sections of an interrupted run with the same arguments.
    part = out.with_name(out.name + ".partial")
    if part.exists():
        try:
            old = json.loads(part.read_text())
            if old.get("args") == vars(a):
                res.update({k: old.get(k) for k in res})
        except ValueError:
            pass

    def checkpoint():
        write_json(part, {**res, "args": vars(a)})

    t0 = time.time()
    try:
        if a.pt and a.test_dir and res["test"] is None:
            import torch
            from model import WingspanNet
            from train import test_eval
            torch.set_num_threads(a.threads)
            st = torch.load(a.pt, weights_only=False)
            model = WingspanNet(st["schema"], **st["arch"])
            model.load_state_dict(st["model"])
            res["test"] = test_eval(model, a.test_dir, a.beta, a.temp, a.test_games)
            res["test"]["pt"] = a.pt
            res["test"]["step"] = st.get("step")
            t = res["test"]
            print(f"panel: test {t['records']} records / {t['games']} games: policy CE {t['policy_ce']:.4f} "
                  f"acc {t['policy_acc']:.3f}  value CE {t['value_ce']:.4f} (uniform {t['value_ce_uniform']:.4f})",
                  flush=True)
            checkpoint()
        if a.net:
            if res["vs_random"] is None:
                res["vs_random"] = arena(f"policy:{a.net}", "random", Path(f"{stem}.vs_random.jsonl"), a)
                checkpoint()
            if a.prev_net and res["vs_prev"] is None:
                res["vs_prev"] = arena(f"policy:{a.net}", f"policy:{a.prev_net}", Path(f"{stem}.vs_prev.jsonl"), a)
                checkpoint()
    except KeyboardInterrupt:
        checkpoint()
        print("panel: interrupted; rerun the same command to continue", flush=True)
        return 130
    res["provenance"] = provenance()
    res["args"] = vars(a)
    res["seconds"] = round(time.time() - t0, 1)
    write_json(out, res)
    try:
        part.unlink()
    except OSError:
        pass
    for k in ("vs_random", "vs_prev"):
        if res[k] and res[k]["utility_mean"] is not None:
            print(f"panel: {k}: utility {res[k]['utility_mean']:.4f} ± {res[k]['utility_ci95'] or float('nan'):.4f} "
                  f"over {res[k]['utility_blocks']} blocks", flush=True)
    print(f"panel: wrote {out}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
