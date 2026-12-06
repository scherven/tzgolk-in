#!/usr/bin/env python3
"""Play every generation of a 2-player core run against bmboucher/wingspan's
net (tools/xbridge/README.md), as the generations appear.

    nohup python3 tools/xarena_watch.py --run c2a > data/runs/c2a/xarena/watch.log 2>&1 &

For each ledger row (accepted or not) it runs xarena with the generation's own
search spec (the gating arena's candidate, pointed at nets/genNNNN.safetensors)
and writes data/runs/RUN/xarena/genNNNN.jsonl (+ .summary.json). Nothing is
kept only in memory: xarena appends each game as it ends and resumes from the
file, and a generation counts as done once its summary exists. Ctrl-C / SIGTERM:
the running xarena finishes its games in flight, then this exits.

--shadow: xarena also logs both sides' choices (genNNNN.shadow.jsonl: our
search in their positions too), and each generation gets a play-style profile
next to its summary (genNNNN.style.json, tools/style_profile.py). A pid file
(data/runs/RUN/xarena/watch.pid) lets the hourly refresh task restart it.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STOP = {"n": 0}
CHILD: dict = {"p": None}


def on_signal(sig, _frame):
    STOP["n"] += 1
    p = CHILD["p"]
    if p is not None and p.poll() is None:
        # xarena: once = finish games in flight, twice = exit now.
        p.send_signal(signal.SIGINT)


def say(msg: str) -> None:
    print(f"{time.strftime('%F %T')} {msg}", flush=True)


def gen_spec(run_dir: Path, row: dict) -> str | None:
    cand = (row.get("gate") or {}).get("candidate") or ""
    g = row["gen"]
    net = run_dir / "nets" / f"gen{g:04d}.safetensors"
    if not cand or not net.exists():
        return None
    return re.sub(r"[^:,]+\.safetensors", str(net), cand)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", default="c2a")
    ap.add_argument("--pairs", type=int, default=50)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--sims", type=int, default=0,
                    help="play with this many sims instead of the run's (to compare runs that self-play with more)")
    ap.add_argument("--shadow", action="store_true", help="log both sides' choices; write genNNNN.style.json")
    ap.add_argument("--poll", type=int, default=300, help="seconds between ledger checks")
    a = ap.parse_args()
    signal.signal(signal.SIGINT, on_signal)
    signal.signal(signal.SIGTERM, on_signal)
    run_dir = ROOT / "data" / "runs" / a.run
    out_dir = run_dir / "xarena"
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "watch.pid").write_text(str(os.getpid()))
    # Pin the binary, like ladder pins its own: a rebuild elsewhere cannot
    # change a run's measurements halfway.
    xbin = run_dir / "bin" / "xarena"
    if not xbin.exists():
        shutil.copy2(ROOT / "target" / "release" / "xarena", xbin)
    say(f"watching {a.run}: {a.pairs} pairs per generation vs their net")
    while STOP["n"] == 0:
        rows = []
        lp = run_dir / "ledger.jsonl"
        if lp.exists():
            rows = [json.loads(l) for l in lp.read_text().splitlines() if l.strip()]
        for row in rows:
            if STOP["n"]:
                break
            g = row["gen"]
            out = out_dir / f"gen{g:04d}.jsonl"
            if out.with_suffix(".summary.json").exists():
                continue
            spec = gen_spec(run_dir, row)
            if spec is None:
                continue
            if a.sims > 0:
                spec = re.sub(r"^mcts:\d+:", f"mcts:{a.sims}:", spec)
            say(f"gen{g:04d}: {spec}")
            cmd = [str(xbin), "--ours", spec, "--theirs", "net", "--pairs", str(a.pairs),
                   "--threads", str(a.threads), "--out", str(out)] + (["--shadow"] if a.shadow else [])
            # The run's own utility, so the search scores game ends the way its net was trained.
            cfg = json.loads((run_dir / "config.json").read_text())
            cmd += ["--beta", str(cfg.get("beta", 0.3)), "--temp", str(cfg.get("temp", 8.0))]
            with open(out_dir / "xarena.log", "a") as log:
                CHILD["p"] = subprocess.Popen(cmd, cwd=ROOT, stdout=log, stderr=log)
                rc = CHILD["p"].wait()
                CHILD["p"] = None
            if rc != 0:
                say(f"gen{g:04d}: xarena exited {rc}")
                if STOP["n"] == 0:
                    time.sleep(60)  # retry later; the games so far are kept
                break
            s = json.loads(out.with_suffix(".summary.json").read_text())
            if a.shadow:
                try:
                    sys.path.insert(0, str(ROOT / "tools"))
                    import style_profile
                    st = style_profile.profile(out)
                    out.with_suffix(".style.json").write_text(json.dumps(st, indent=1) + "\n")
                    o = st["ours"]
                    say(f"gen{g:04d}: style distance to theirs {st['distance']:.2f}, bird cosine {st['bird_cosine']:.3f}, "
                        f"r2 food {o['r2_food']:.2f}, grass up {o['up_grass']:.2f}, brown/game {o['brown_used_pg']:.1f}")
                except Exception as e:  # never stop the watcher over a profile
                    say(f"gen{g:04d}: style profile failed: {e!r}")
            say(f"gen{g:04d}: win share {s['our_win_share'][0]:.3f}, margin {s['our_margin'][0]:+.1f}, "
                f"fallback {s['fallback_rate']:.4f}")
        for _ in range(a.poll):
            if STOP["n"]:
                break
            time.sleep(1)
    say("stopped")


if __name__ == "__main__":
    sys.exit(main())
