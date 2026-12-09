#!/usr/bin/env python3
"""Live progress of a PPO run (any game): a bar, rates, the latest metrics,
the action mix and evaluations.

    watch.py RUN_DIR [RUN_DIR ...] [--once] [--every 5]

Reads only RUN_DIR/status.json, log.jsonl and eval/*.json. Safe to start and
stop at any time; it never touches the run.
"""

from __future__ import annotations

import json
import sys
import time
from pathlib import Path


def hms(s: float) -> str:
    s = max(0, int(s))
    return f"{s // 3600}:{s // 60 % 60:02d}:{s % 60:02d}"


def bar(done: int, total: int, width: int = 40) -> str:
    f = done / max(1, total)
    k = round(f * width)
    return "[" + "█" * k + "░" * (width - k) + f"] {done}/{total}  {100 * f:.1f}%"


def tail_rows(p: Path, k: int) -> list[dict]:
    if not p.exists():
        return []
    lines = p.read_text().splitlines()[-k:]
    return [json.loads(x) for x in lines if x.strip()]


def render(run: Path) -> str:
    out = [f"run {run.name}   ({time.strftime('%H:%M:%S')})"]
    st_p = run / "status.json"
    if not st_p.exists():
        return "\n".join(out + ["waiting for the first iteration..."])
    st = json.loads(st_p.read_text())
    if st.get("stop_at"):
        t0, t1 = st["first_start"], st["stop_at"]
        out.append(bar(int(min(time.time(), t1) - t0), int(t1 - t0)).replace(f"/{int(t1 - t0)}", f"/{int(t1 - t0)} s")
                   + f"   iteration {st['iter']}   ends {time.strftime('%H:%M', time.localtime(t1))}")
    else:
        out.append(bar(st["iter"], st["iters"]))
    age = time.time() - time.mktime(time.strptime(st["updated"], "%Y-%m-%d %H:%M:%S"))
    stale = f"   (no update for {hms(age)})" if age > 5 * st["sec_per_iter"] + 60 else ""
    out.append(f"{st['sec_per_iter']:.1f} s/iteration   elapsed {hms(st['elapsed_s'])}   eta {hms(st['eta_s'])}{stale}")
    rows = tail_rows(run / "log.jsonl", 10)
    if rows:
        r = rows[-1]
        out.append("")
        out.append(f"games/s {r['games_per_s']:.0f}   decisions/game {r['dec_per_game']:.0f}   "
                   f"collect {r['collect_s']}s + update {r['update_s']}s")
        out.append(f"mean score {r['mean_score']:.1f}   |margin| {r['abs_margin']:.1f}   critic EV {r['critic_ev']:.2f}")
        out.append(f"entropy act {r['ent_act']:.2f} / sub {r['ent_sub']:.2f}   kl {r['kl']:.4f}   clip {r['clip']:.3f}   "
                   f"Rust/Torch parity {r['parity_max_abs']:.0e}")
        g = r.get("groups", {})
        if g:
            out.append("turn actions: " + "  ".join(f"{k} {100 * v:.0f}%" for k, v in sorted(g.items(), key=lambda kv: -kv[1])
                                                     if v >= 0.005))
        sc = [x["mean_score"] for x in rows]
        out.append("score, last 10 iterations: " + " ".join(f"{x:.0f}" for x in sc))
    ev = sorted((run / "eval").glob("i*.json")) if (run / "eval").exists() else []
    if ev:
        out.append("")
        out.append("evaluations (argmax net vs opponent, paired deals; score margin ± 95% CI):")
        for p in ev[-8:]:
            try:
                e = json.loads(p.read_text())
            except json.JSONDecodeError:
                continue
            opp = e["b"].split("/")[-1].replace(".safetensors", "")
            out.append(f"  {p.stem.split('-vs-')[0]} vs {opp:<14} {e['margin']:+6.1f} ± {e['margin_ci95']:.1f}   "
                       f"win {100 * e['win']:.0f}%   ({e['deals']} deals)")
    return "\n".join(out)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    args = sys.argv[1:]
    every = float(args[args.index("--every") + 1]) if "--every" in args else 5.0
    once = "--once" in args
    runs = [Path(x) for i, x in enumerate(args) if not x.startswith("--") and (i == 0 or args[i - 1] != "--every")]
    while True:
        txt = ("\n\n" + "─" * 100 + "\n\n").join(render(r) for r in runs)
        if once:
            print(txt)
            return
        sys.stdout.write("\x1b[2J\x1b[H" + txt + "\n")
        sys.stdout.flush()
        time.sleep(every)


if __name__ == "__main__":
    main()
