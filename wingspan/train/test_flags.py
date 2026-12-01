#!/usr/bin/env python3
"""Checks for train.py's experiment flags (small: seconds to a few minutes).

    test_flags.py --data REPLAY_DIR [--data2 DIR] [--test-dir DIR] --work SCRATCH
                  [--old OLD_TRAIN_PY]

Unit checks (no training): --value-positions picks exactly K records per game
and is a function of (uid, ply); --value-per-game weights sum to 1 per game;
rescaled card dropout is unbiased; Window(max_games) keeps the newest games;
PerHead keeps the right checkpoints.

Run checks: a tiny training per flag finishes and writes final.pt/args.json
(and test.json with --test-dir). With --old (a copy of the previous
train.py, e.g. from `git show HEAD:wingspan/train/train.py`, next to the old
replay.py/model.py) the default flags must reproduce its loss.jsonl exactly;
both runs start from torch.manual_seed(7), since train.py without
--init-seed does not seed torch.

Generate data with e.g.
    target/release/selfplay --agent mcts:8:rollout --games 40 --threads 2 --sets all --out DIR
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from replay import Window  # noqa: E402
import train as T  # noqa: E402

PY = sys.executable
SEEDED = """import runpy, sys, os, torch
torch.manual_seed(7)
script = sys.argv[1]
sys.argv = sys.argv[1:]
sys.path.insert(0, os.path.dirname(script))
try:
    runpy.run_path(script, run_name="__main__")
except SystemExit as e:
    sys.exit(e.code)
"""


def ok(cond, msg):
    print(("  ok   " if cond else "  FAIL ") + msg, flush=True)
    if not cond:
        ok.failed += 1


ok.failed = 0


def unit(data: Path):
    win = Window([data], 1 << 62)
    print(f"unit: {win.n} records, {len(win.games)} games")
    # Every record of every game, parsed in one go (tiny data).
    b = win.parse(win.rows(np.arange(win.n)))
    for k in (1, 8, 16):
        sel = T.value_selected(b, k)
        per = {}
        for u, s in zip(b["uid"].tolist(), sel.tolist()):
            per[u] = per.get(u, 0) + s
        want = {u: min(k, int(n)) for u, n in zip(b["uid"].tolist(), b["n_in_game"].tolist())}
        ok(per == want, f"value-positions {k}: exactly min(k, n) records per game")
    # Deterministic and independent of batch composition.
    perm = np.random.default_rng(0).permutation(win.n)[:500]
    b2 = win.parse(win.rows(perm))  # rows() sorts, so compare by (uid, ply)
    s_all = {(u, p): s for u, p, s in zip(b["uid"].tolist(), b["ply"].tolist(), T.value_selected(b, 8).tolist())}
    s_sub = {(u, p): s for u, p, s in zip(b2["uid"].tolist(), b2["ply"].tolist(), T.value_selected(b2, 8).tolist())}
    ok(all(s_all[k] == v for k, v in s_sub.items()), "value-positions: same choice in any batch")
    w = T.value_weights(b, True, 0).numpy()
    per = {}
    for u, x in zip(b["uid"].tolist(), w.tolist()):
        per[u] = per.get(u, 0.0) + x
    ok(all(abs(v - 1) < 1e-4 for v in per.values()), "value-per-game: weights sum to 1 per game")
    w = T.value_weights(b, True, 8).numpy()
    per = {}
    for u, x in zip(b["uid"].tolist(), w.tolist()):
        per[u] = per.get(u, 0.0) + x
    ok(all(abs(v - 1) < 1e-4 for v in per.values()), "value-per-game + positions 8: weights sum to 1 per game")
    ok(T.value_weights(b, False, 0) is None, "defaults: no value weights (plain mean)")

    # Card dropout: rescale/random keep the card-embedding sum unbiased; plain halves it.
    from model import WingspanNet
    torch.manual_seed(0)
    m = WingspanNet(win.schema, width=16, blocks=1)
    bb = win.parse(win.rows(np.arange(min(win.n, 256))))
    cards = torch.from_numpy(bb["cards"])
    full = m.stem_cards(cards).sum().item()
    p = 0.5
    est = {"plain": [], "rescale": [], "random": []}
    for _ in range(40):
        mask = torch.rand(cards.shape) < p
        c = cards.masked_fill(mask, m.n_card_rows)
        est["plain"].append(m.stem_cards(c).sum().item())
        est["rescale"].append(m.stem_cards(c, per_sample_weights=torch.full(c.shape, 1 / (1 - p))).sum().item())
        pi = torch.rand(cards.shape[0], 1) * p
        c = cards.masked_fill(torch.rand(cards.shape) < pi, m.n_card_rows)
        est["random"].append(m.stem_cards(c, per_sample_weights=(1 / (1 - pi)).expand(c.shape).contiguous()).sum().item())
    r = {k: np.mean(v) / full for k, v in est.items()}
    ok(abs(r["plain"] - 0.5) < 0.05 and abs(r["rescale"] - 1) < 0.05 and abs(r["random"] - 1) < 0.08,
       f"drop modes: E[sum]/full = {', '.join(f'{k} {v:.3f}' for k, v in r.items())}")
    # Inference graph unchanged: no card_weight == plain sum.
    with torch.no_grad():
        a = m(torch.from_numpy(np.ascontiguousarray(bb["dense"])), cards)
        c = m(torch.from_numpy(np.ascontiguousarray(bb["dense"])), cards, card_weight=torch.ones(cards.shape))
    ok(all(torch.allclose(x, y, atol=1e-5) for x, y in zip(a, c)), "card_weight=1 equals the plain forward")

    # Window by games.
    k = max(1, len(win.games) // 3)
    wg = Window([data], 1 << 62, max_games=k)
    ok(len(wg.games) == k and wg.n == int(wg.games[:, 1].sum()), f"window-games {k}: {len(wg.games)} games, {wg.n} records")
    r0 = wg.parse(wg.rows(wg.games[:, 0]))
    ok(bool((r0["ply"] == 0).all()) and np.array_equal(r0["uid"], wg.game_uid), "window-games: game table points at plies 0")
    sel = win.pick_games(5, holdout=None)
    ok(np.array_equal(sel, win.pick_games(5, holdout=None)) and len(sel) == min(5, len(win.games)),
       "pick_games deterministic")

    # PerHead bookkeeping.
    with tempfile.TemporaryDirectory() as td:
        ph = T.PerHead(Path(td), 0.01)
        sd = {"x": torch.zeros(1)}
        for step, pol, val in [(10, 1.0, 1.30), (20, 0.9, 1.305), (30, 1.1, 1.29), (40, 0.8, 1.40)]:
            ph.add(step, pol, val, sd)
        ok(ph.selected()["step"] == 10, f"per-head picks step 10 (got {ph.selected()['step']})")
        ok(sorted(e["step"] for e in ph.entries) == [10, 30] and len(list(Path(td).glob("step*.pt"))) == 2,
           f"per-head keeps only selectable checkpoints {[e['step'] for e in ph.entries]}")
        ok([e["step"] for e in T.PerHead(Path(td), 0.01).entries] == [10, 30], "per-head index reloads")


def run(args: list, out: Path, train_py: Path = HERE / "train.py", seeded=False) -> int:
    if seeded:
        f = out.parent / "_seeded.py"
        f.write_text(SEEDED)
        cmd = [PY, str(f), str(train_py), *map(str, args), "--out", str(out)]
    else:
        cmd = [PY, str(train_py), *map(str, args), "--out", str(out)]
    r = subprocess.run(cmd, capture_output=True, text=True)
    (out.parent / (out.name + ".log")).write_text(r.stdout + r.stderr)
    return r.returncode


def rows(p: Path):
    return [{k: v for k, v in json.loads(l).items() if k != "t"} for l in p.read_text().splitlines()]


def runs(a):
    work = Path(a.work)
    work.mkdir(parents=True, exist_ok=True)
    base = ["--replay", a.data, "--steps", 40, "--batch", 32, "--width", 32, "--blocks", 1, "--threads", 2,
            "--log-every", 10, "--ckpt-every", 20, "--card-drop", 0.5, "--seed", 3]
    if a.old:
        for name, extra in [("default", []), ("default-nodrop", ["--card-drop", 0.0])]:
            for tag, py in [("old", Path(a.old)), ("new", HERE / "train.py")]:
                shutil.rmtree(work / f"{name}-{tag}", ignore_errors=True)
                rc = run(base + extra, work / f"{name}-{tag}", py, seeded=True)
                ok(rc == 0, f"{name} {tag} runs")
            same = rows(work / f"{name}-old" / "loss.jsonl") == rows(work / f"{name}-new" / "loss.jsonl")
            ok(same, f"{name}: loss.jsonl identical to the old train.py")
    flags = {
        "drop-rescale": ["--drop-mode", "rescale"],
        "drop-random": ["--drop-mode", "random"],
        "value-per-game": ["--value-per-game", 1],
        "value-positions": ["--value-positions", 8],
        "vpg+vpos": ["--value-per-game", 1, "--value-positions", 8],
        "early-floor0": ["--early-floor", 0],
        "per-head": ["--early-metric", "per-head"],
        "val-games": ["--val-games", 2],
        "window-games": ["--window-games", 10],
        "steps-per-record": ["--steps-per-record", 0.1],
        "init-seed": ["--init-seed", 1],
    }
    if a.test_dir:
        flags["test-dir"] = ["--test-dir", a.test_dir, "--test-games", 3]
    if a.data2:
        flags["reservoir"] = ["--reservoir", a.data2, "--reservoir-share", 0.3]
        flags["reservoir-decay"] = ["--reservoir", a.data2, "--reservoir-share", "0.3:0.1"]
    for name, extra in flags.items():
        out = work / f"flag-{name}"
        shutil.rmtree(out, ignore_errors=True)
        rc = run(base + extra, out)
        good = rc == 0 and (out / "final.pt").exists() and (out / "args.json").exists()
        if good:
            info = json.loads((out / "args.json").read_text())
            good = "provenance" in info and "derived" in info
        if name == "test-dir":
            good = good and (out / "test.json").exists()
            t = json.loads((out / "test.json").read_text())["test"] if good else {}
            good = good and t.get("games") == 3 and t["value_ce"] > 0
        if name == "steps-per-record":
            info = json.loads((out / "args.json").read_text())
            good = good and info["args"]["steps"] == int(np.ceil(0.1 * info["derived"]["new_records"] / 32))
        ok(good, f"flag {name} runs (see {out}.log)")
    # init-seed: the same seed reproduces a run exactly (train.py alone does not seed torch).
    o1, o2 = work / "seedA", work / "seedB"
    for o in (o1, o2):
        shutil.rmtree(o, ignore_errors=True)
    run(base + ["--init-seed", 4], o1)
    run(base + ["--init-seed", 4], o2)
    ok(rows(o1 / "loss.jsonl") == rows(o2 / "loss.jsonl"), "--init-seed: two runs identical")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True)
    ap.add_argument("--data2", default=None, help="second replay dir (reservoir)")
    ap.add_argument("--test-dir", default=None)
    ap.add_argument("--work", required=True)
    ap.add_argument("--old", default=None, help="old train.py to compare default loss.jsonl against")
    ap.add_argument("--skip-runs", action="store_true")
    a = ap.parse_args()
    torch.set_num_threads(2)
    unit(Path(a.data))
    if not a.skip_runs:
        runs(a)
    print("ALL OK" if ok.failed == 0 else f"{ok.failed} FAILED")
    return 1 if ok.failed else 0


if __name__ == "__main__":
    sys.exit(main())
