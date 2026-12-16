#!/usr/bin/env python3
"""How is the Wingspan training run doing?  Read-only; safe to run any time.

    python3 tools/progress.py                 # newest run, one snapshot
    python3 tools/progress.py --run all4      # a named run
    python3 tools/progress.py --watch 30      # refresh every 30 s (Ctrl-C to quit)

Shows: whether the supervisor is alive, a progress bar for the generation being
built (self-play -> training -> export -> arena), and how the nets are doing:
average points per game of each generation's net against the fixed rollout
anchor and against the previous best, win share, and training loss.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUNS = Path(os.environ.get("WINGSPAN_RUNS", ROOT / "data" / "runs"))
W = 32


def bar(frac: float, width: int = W) -> str:
    frac = max(0.0, min(1.0, frac))
    full = int(frac * width)
    part = " ▏▎▍▌▋▊▉"[int((frac * width - full) * 8)] if full < width else ""
    return "▕" + "█" * full + part + " " * (width - full - len(part)) + "▏" + f" {frac*100:5.1f}%"


def spark(vals: list[float]) -> str:
    if not vals:
        return ""
    lo, hi = min(vals), max(vals)
    ticks = "▁▂▃▄▅▆▇█"
    return "".join(ticks[int((v - lo) / (hi - lo + 1e-9) * 7)] for v in vals)


def jload(p: Path):
    try:
        return json.loads(p.read_text())
    except (OSError, ValueError):
        return None


def jlines(p: Path) -> list[dict]:
    out = []
    try:
        for line in p.read_text().splitlines():
            try:
                out.append(json.loads(line))
            except ValueError:
                pass
    except OSError:
        pass
    return out


def count_lines(p: Path) -> int:
    try:
        with p.open() as f:
            return sum(1 for l in f if l.strip())
    except OSError:
        return 0


def alive(pid) -> bool:
    try:
        os.kill(int(pid), 0)
        return True
    except (OSError, TypeError, ValueError):
        return False


def ago(ts) -> str:
    try:
        s = time.time() - float(ts)
    except (TypeError, ValueError):
        return str(ts) if ts else "?"
    return f"{s:.0f}s ago" if s < 120 else f"{s/60:.0f} min ago" if s < 7200 else f"{s/3600:.1f} h ago"


def cfg_of(run: Path) -> dict:
    c = {"players": 4, "games": 3000, "bootstrap_games": 6000, "steps": 3000, "arena_blocks": 50, "anchor_blocks": 25}
    c.update(jload(run / "config.json") or {})
    return c


def current_stage(run: Path, c: dict, g: int) -> tuple[str, float, str]:
    """(stage name, overall fraction of this generation, detail)."""
    work = run / "work" / f"gen{g:04d}"
    # 1. self-play into replay/g{g-1}
    rep = run / "replay" / f"g{g-1:04d}"
    target = c["bootstrap_games"] if g == 1 else c["games"]
    prog = jload(rep / "progress.json") or {}
    games = int(prog.get("games", 0))
    target = int(prog.get("target", target) or target)
    if games < target:
        rate = prog.get("games_per_hour")
        eta = f", ~{(target-games)/rate*60:.0f} min left" if rate else ""
        return "self-play", 0.55 * games / target, f"{games}/{target} games ({rate or 0:.0f}/h{eta})"
    # 2. training
    losses = jlines(work / "loss.jsonl")
    step = losses[-1].get("step", 0) if losses else 0
    if not (work / "final.pt").exists():
        return "training", 0.55 + 0.25 * step / c["steps"], f"step {step}/{c['steps']}" + (
            f", loss {losses[-1].get('train_loss', 0):.3f}" if losses else "")
    # 3. export + parity
    if not (work / "parity.ok").exists():
        return "export", 0.80, "exporting and checking Rust/PyTorch parity"
    # 4. arenas
    done = count_lines(work / "arena-best.jsonl")
    if c.get("gate") == "sprt":
        # Chunked until the SPRT decides; the cap bounds the bar.
        cap = c.get("sprt_max_blocks", 400) * c["players"]
        if not (work / "sprt.json").exists():
            return "arena vs best (SPRT)", 0.82 + 0.14 * min(done, cap) / cap, f"{done} games (<= {cap})"
    else:
        want = c["arena_blocks"] * c["players"]
        if not (work / "arena-best.summary.json").exists() or done < want:
            return "arena vs best", 0.82 + 0.14 * min(done, want) / want, f"{done}/{want} games"
    awant = c["anchor_blocks"] * c["players"]
    adone = count_lines(work / "arena-anchor.jsonl")
    if c.get("panel") and adone >= awant:
        return "panel", 0.99, "tools/panel.py (test losses, vs random, vs previous gen)"
    return "arena vs rollout anchor", 0.96 + 0.04 * min(adone, awant) / max(awant, 1), f"{adone}/{awant} games"


def show(run: Path) -> None:
    c = cfg_of(run)
    rows = jlines(run / "ledger.jsonl")
    st = jload(run / "status.json") or {}
    g = (max((r["gen"] for r in rows), default=0)) + 1
    up = alive(st.get("pid"))
    print(f"\033[1mWingspan training — run {run.name}\033[0m   "
          f"({c['players']} players, sets: {c.get('sets', 'core')}, {c.get('sims', '?')} sims)")
    state = st.get("state", "?")
    print(f"supervisor: {'RUNNING' if up else 'NOT RUNNING'} ({state}, updated {ago(st.get('updated'))}"
          f", up {st.get('uptime_h', '?')} h, disk free {st.get('disk_free_gb', '?')} GB)")
    if st.get("last_error"):
        print(f"last error: {str(st['last_error'])[:160]}")
    stage, frac, detail = current_stage(run, c, g)
    print(f"\nbuilding gen {g:>3}  {bar(frac)}  {stage}: {detail}")
    print(f"generations done: {len(rows)}   best net: {st.get('best') or ('rollout' if not any(r.get('accepted') for r in rows) else '?')}")

    if not rows:
        print("\n(no finished generation yet — the first one also plays the rollout bootstrap games)")
        return
    print(f"\n{'gen':>4} {'':3} {'vs best: win':>13} {'pts':>6} {'table':>6}   {'vs rollout: win':>16} {'pts':>6} {'table':>6}   {'loss':>6}")
    anchor_pts, anchor_win = [], []
    for r in rows[-15:]:
        gt, an = r.get("gate") or {}, r.get("anchor") or {}
        loss = (r.get("loss_last") or {}).get("val_loss")
        print(f"{r['gen']:>4} {'✔' if r.get('accepted') else '✘':>3} "
              f"{gt.get('win_share', 0):>8.3f}±{gt.get('win_share_ci95', 0):.2f} {gt.get('candidate_mean_score', 0):>6.1f} {gt.get('table_mean_score', 0):>6.1f}   "
              f"{an.get('win_share', 0):>11.3f}±{an.get('win_share_ci95', 0):.2f} {an.get('candidate_mean_score', 0):>6.1f} {an.get('table_mean_score', 0):>6.1f}   "
              f"{loss if loss is None else f'{loss:.3f}':>6}")
    for r in rows:
        an = r.get("anchor") or {}
        if an:
            anchor_pts.append(an.get("candidate_mean_score", 0))
            anchor_win.append(an.get("win_share", 0))
    if anchor_pts:
        null = 1 / c["players"]
        print(f"\naverage points per game vs the rollout anchor: {anchor_pts[-1]:.1f}  (first gen {anchor_pts[0]:.1f})  {spark(anchor_pts)}")
        print(f"win share vs the rollout anchor: {anchor_win[-1]:.3f}  (an equal player wins {null:.2f})  {spark(anchor_win)}")
    acc = sum(1 for r in rows if r.get("accepted"))
    print(f"accepted {acc}/{len(rows)} generations")
    last = rows[-1]
    if last.get("sprt"):
        sp = last["sprt"]
        print(f"last gate: SPRT {sp['p0']} vs {sp['p1']}, {sp['decided_by']} after {sp['blocks']} blocks -> "
              f"{'accept' if sp['accept'] else 'reject'}")
    pt = (last.get("panel") or {}).get("test") or {}
    if pt:
        print(f"last panel (test): policy CE {pt.get('policy_ce')}, value CE {pt.get('value_ce')} "
              f"(uniform {pt.get('value_ce_uniform')}), policy acc {pt.get('policy_acc')}")
    for al in st.get("alerts") or []:
        print(f"ALERT {al}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--run", help="run name (default: the most recently updated run)")
    ap.add_argument("--watch", type=float, default=0, help="refresh every N seconds")
    a = ap.parse_args()
    if not RUNS.exists():
        print(f"no runs yet ({RUNS})")
        return 1
    while True:
        if a.run:
            run = RUNS / a.run
        else:
            runs = [d for d in RUNS.iterdir() if (d / "config.json").exists()]
            if not runs:
                print("no runs yet")
                return 1
            run = max(runs, key=lambda d: max((p.stat().st_mtime for p in d.rglob("*.json*")), default=0))
        if a.watch:
            print("\033[2J\033[H", end="")
        show(run)
        if not a.watch:
            return 0
        print(f"\n(refreshing every {a.watch:.0f}s — Ctrl-C to quit)")
        try:
            time.sleep(a.watch)
        except KeyboardInterrupt:
            return 0


if __name__ == "__main__":
    sys.exit(main())
