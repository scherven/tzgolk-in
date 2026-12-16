#!/usr/bin/env python3
"""Head-to-head checks of a branch against its parent and a different-style run.

    h2h_watch.py watch [--branch 4p-lead --parent 4p-b --other 4p-a --at 780]
                       [--every 200 --until 1600 --deals 1000 --poll 120]
    h2h_watch.py report [--png FILE]

At each branch checkpoint k (0, every, ..., until) it plays, with the arena's
paired deals and seat rotation (one net against three copies of another, both
nets argmax):
    branch(k) vs parent(at+k), parent(at+k) vs branch(k),
    branch(k) vs other(at+k),  other(at+k) vs branch(k),
    parent(at+k) vs other(at+k), other(at+k) vs parent(at+k)
so the branch and the parent are compared after the same amount of training
since the branch point, and the parent's rows against `other` are the control.
k = 0 is a sanity check (the branch's first net is the parent's weights).

Results are appended to brass/data.nosync/h2h/<branch>.jsonl, one line per
matchup, and finished matchups are skipped, so a restart resumes. It waits for
nets that don't exist yet and exits once `until` is done (or when the branch's
training service has stopped and its nets will never come). SIGTERM / Ctrl-C:
stop after the current matchup.
"""

from __future__ import annotations

import argparse
import json
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUNS = ROOT / "brass/data.nosync/runs"
OUT = ROOT / "brass/data.nosync/h2h"
stopping = False


def on_signal(sig, frame):
    global stopping
    stopping = True


def net(run: str, it: int) -> Path:
    return RUNS / run / "nets" / f"i{it:05d}.safetensors"


def done_keys(path: Path) -> set:
    if not path.exists():
        return set()
    return {(r["k"], r["a"], r["b"]) for r in map(json.loads, path.read_text().splitlines()) if r}


def service_running(name: str) -> bool:
    r = subprocess.run([sys.executable, str(ROOT / "selfplay/tools/service.py"), "status", name], capture_output=True, text=True)
    return ": running" in r.stdout


def arena(binp: Path, a: Path, b: Path, deals: int) -> dict | None:
    cmd = [str(binp), "arena", "--a", f"net:{a}", "--b", f"net:{b}", "--deals", str(deals), "--players", "4",
           "--threads", "4", "--seed", "11", "--quiet"]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        print(f"   arena failed ({p.returncode}): {p.stderr[-500:]}", flush=True)
        return None
    return json.loads(p.stdout)


def watch(a):
    signal.signal(signal.SIGTERM, on_signal)
    signal.signal(signal.SIGINT, on_signal)
    OUT.mkdir(parents=True, exist_ok=True)
    res = OUT / f"{a.branch}.jsonl"
    # Pin the game binary: a rebuild can't change the checks halfway.
    binp = OUT / "bin" / "brass-sp"
    if not binp.exists():
        binp.parent.mkdir(exist_ok=True)
        shutil.copy2(ROOT / "brass/ai/target/release/brass-sp", binp)
    names = {"branch": a.branch, "parent": a.parent, "other": a.other}
    pairs = [("branch", "parent"), ("parent", "branch"), ("branch", "other"), ("other", "branch"),
             ("parent", "other"), ("other", "parent")]
    for k in range(0, a.until + 1, a.every):
        nets = {"branch": net(a.branch, k), "parent": net(a.parent, a.at + k), "other": net(a.other, a.at + k)}
        while not stopping and not all(p.exists() for p in nets.values()):
            if not nets["branch"].exists() and not service_running(a.service):
                print(f"{a.branch} i{k} will never come (training stopped); done", flush=True)
                return
            time.sleep(a.poll)
        if stopping:
            break
        done = done_keys(res)
        for x, y in pairs:
            if stopping or (k, names[x], names[y]) in done:
                continue
            t0 = time.time()
            r = arena(binp, nets[x], nets[y], a.deals)
            if r is None:
                continue
            row = {"k": k, "a": names[x], "b": names[y], "a_net": str(nets[x]), "b_net": str(nets[y]),
                   "margin": r["margin"], "margin_ci95": r["margin_ci95"], "win": r["win"], "win_ci95": r["win_ci95"],
                   "deals": r["deals"], "when": time.strftime("%F %T")}
            with open(res, "a") as f:
                f.write(json.dumps(row) + "\n")
            print(f"{time.strftime('%H:%M:%S')} k={k:4d}  1 x {names[x]:7s} vs 3 x {names[y]:7s}: "
                  f"margin {r['margin']:+5.1f} ± {r['margin_ci95']:.1f}, win {r['win']:.1%} ± {r['win_ci95']:.1%}"
                  f"  ({time.time() - t0:.0f}s)", flush=True)
    print("stopped" if stopping else f"all checkpoints up to {a.until} done", flush=True)


def report(a):
    res = OUT / f"{a.branch}.jsonl"
    rows = [json.loads(l) for l in res.read_text().splitlines() if l.strip()]
    pairs = sorted({(r["a"], r["b"]) for r in rows})
    ks = sorted({r["k"] for r in rows})
    by = {(r["k"], r["a"], r["b"]): r for r in rows}
    print("win share of the lone net (25% = even), then its margin; ± are 95% CIs")
    print(f"{'k':>5s}  " + "  ".join(f"{x + ' v 3 ' + y:>17s}" for x, y in pairs))
    for k in ks:
        cells = []
        for x, y in pairs:
            r = by.get((k, x, y))
            cells.append(f"{r['win']:5.1%} {r['margin']:+5.1f}" if r else f"{'':>12s}")
        print(f"{k:5d}  " + "  ".join(f"{c:>17s}" for c in cells))
    if a.png:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        fig, ax = plt.subplots(1, 2, figsize=(11, 4))
        for x, y in pairs:
            pts = [(k, by[(k, x, y)]) for k in ks if (k, x, y) in by]
            kk = [k for k, _ in pts]
            for i, key in enumerate(("win", "margin")):
                v = [r[key] for _, r in pts]
                ci = [r[key + "_ci95"] for _, r in pts]
                ax[i].errorbar(kk, v, yerr=ci, marker="o", capsize=3, label=f"1 × {x} vs 3 × {y}")
        ax[0].axhline(0.25, color="grey", lw=0.8)
        ax[1].axhline(0, color="grey", lw=0.8)
        ax[0].set_title("Win share of the lone net")
        ax[1].set_title("Margin of the lone net (VP)")
        for x_ in ax:
            x_.set_xlabel(f"{a.branch} iterations since the branch")
        ax[0].legend(fontsize=7)
        fig.tight_layout()
        fig.savefig(a.png, dpi=130)
        print(f"wrote {a.png}")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    w = sub.add_parser("watch")
    for p in (w, sub.add_parser("report")):
        p.add_argument("--branch", default="4p-lead")
    w.add_argument("--parent", default="4p-b")
    w.add_argument("--other", default="4p-a")
    w.add_argument("--at", type=int, default=780, help="the parent's iteration at the branch point")
    w.add_argument("--service", default="brass-lead", help="the branch's training service")
    w.add_argument("--every", type=int, default=200)
    w.add_argument("--until", type=int, default=1600)
    w.add_argument("--deals", type=int, default=1000)
    w.add_argument("--poll", type=int, default=120)
    sub.choices["report"].add_argument("--png", default=None)
    a = ap.parse_args()
    watch(a) if a.cmd == "watch" else report(a)


if __name__ == "__main__":
    main()
