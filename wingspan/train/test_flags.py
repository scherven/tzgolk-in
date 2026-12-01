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
--prefetch 4 must reproduce the serial run bit for bit; --device mps (when
available) must run, save CPU tensors and land near the cpu run's val loss.

Generate data with e.g.
    target/release/selfplay --agent mcts:8:rollout --games 40 --threads 2 --sets all --out DIR
"""

from __future__ import annotations

import argparse
import json
import math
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

    # V1(b): value-only records (zero visits) leave the policy loss, keep value/score.
    m.eval()
    with torch.no_grad():
        bv = {k2: (v.copy() if isinstance(v, np.ndarray) else v) for k2, v in bb.items()}
        zero = np.zeros(bv["batch"], dtype=bool)
        zero[::3] = True
        bv["pol_n"][zero] = 0
        cnt: dict = {}
        _, s_all = T.losses(m, bb, 0.3, 8.0)
        _, s_v = T.losses(m, bv, 0.3, 8.0, counts=cnt)
        sub = {k2: (v[~zero] if isinstance(v, np.ndarray) else int((~zero).sum())) for k2, v in bb.items()}
        _, s_sub = T.losses(m, sub, 0.3, 8.0)
    ok(cnt["policy_rows"] == int((~zero).sum()), "V1(b): policy rows counted")
    ok(abs(s_v["policy"] - s_sub["policy"]) < 1e-5 and abs(s_v["policy_acc"] - s_sub["policy_acc"]) < 1e-6
       and abs(s_v["policy_entropy"] - s_sub["policy_entropy"]) < 1e-5,
       f"V1(b): policy stats = those of the policy records only ({s_v['policy']:.5f} vs {s_sub['policy']:.5f})")
    ok(s_v["value"] == s_all["value"] and s_v["score_mse"] == s_all["score_mse"],
       "V1(b): value/score losses still use every record")
    # Evaluation-only card scale (ab_train's F1 size check).
    ev1 = T.evaluate(m, win, np.arange(min(win.n, 300)), 0.3, 8.0)
    ev1b = T.evaluate(m, win, np.arange(min(win.n, 300)), 0.3, 8.0, card_scale=1.0)
    ev5 = T.evaluate(m, win, np.arange(min(win.n, 300)), 0.3, 8.0, card_scale=0.5)
    ok(ev1 == ev1b and ev5["value"] != ev1["value"] and "policy_records" not in ev1,
       "card_scale 1 is the plain evaluation; 0.5 changes it")
    # Low-overlap subset: deterministic, about a quarter of the test games.
    from replay import low_overlap_games, card_identity_map
    _, how = card_identity_map(win.n_card_rows)
    lo1 = low_overlap_games([data], [data])
    lo2 = low_overlap_games([data], [data])
    sc = sorted(lo1["scores"].values())
    ok(lo1 == lo2 and lo1["identity"] == how == "identity" and 0 < lo1["subset_games"] <= len(sc)
       and all(lo1["scores"][str(u)] <= lo1["cut"] for u in lo1["uids"]),
       f"low-overlap subset: {lo1['subset_games']}/{lo1['test_games']} games, cut {lo1['cut']:.4f}")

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
        cmp = [("default", []), ("default-nodrop", ["--card-drop", 0.0])]
        if a.test_dir:
            cmp.append(("default-test", ["--test-dir", a.test_dir]))
        for name, extra in cmp:
            for tag, py in [("old", Path(a.old)), ("new", HERE / "train.py")]:
                shutil.rmtree(work / f"{name}-{tag}", ignore_errors=True)
                rc = run(base + extra, work / f"{name}-{tag}", py, seeded=True)
                ok(rc == 0, f"{name} {tag} runs")
            same = rows(work / f"{name}-old" / "loss.jsonl") == rows(work / f"{name}-new" / "loss.jsonl")
            ok(same, f"{name}: loss.jsonl identical to the old train.py")
            if (work / f"{name}-old" / "test.json").exists():
                t_old = json.loads((work / f"{name}-old" / "test.json").read_text())
                t_new = json.loads((work / f"{name}-new" / "test.json").read_text())
                ok(t_old == t_new, f"{name}: test.json identical to the old train.py")
            w_old = torch.load(work / f"{name}-old" / "final.pt", weights_only=False)["model"]
            w_new = torch.load(work / f"{name}-new" / "final.pt", weights_only=False)["model"]
            ok(all(torch.equal(w_old[k], w_new[k]) for k in w_old), f"{name}: final.pt weights bit-identical")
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
    # V1(b) end to end: a replay dir whose every other game is value-only (visits zeroed).
    vo = work / "vo-replay"
    shutil.rmtree(vo, ignore_errors=True)
    vo.mkdir()
    src = Path(a.data)
    shutil.copy(src / "schema.json", vo / "schema.json")
    sch = json.loads((src / "schema.json").read_text())
    for p in sorted(src.glob("*.wsr")):
        buf = np.fromfile(p, dtype=np.uint8).reshape(-1, sch["record_size"])
        uid = buf[:, 8:16].copy().view("<u8")[:, 0]
        z = (uid % np.uint64(2)) == 0
        buf[np.ix_(z, np.arange(sch["off_pol_n"], sch["off_pol_n"] + 2 * sch["pol_cap"]))] = 0
        buf.tofile(vo / p.name)
    out = work / "flag-value-only-data"
    shutil.rmtree(out, ignore_errors=True)
    rc = run(["--replay", vo, *base[2:], "--test-dir", vo], out)
    good = rc == 0 and (out / "final.pt").exists()
    if good:
        last = rows(out / "loss.jsonl")[-1]
        t = json.loads((out / "test.json").read_text())["test"]
        good = all(math.isfinite(last[k]) for k in ("train_policy", "val_policy", "train_value")) \
            and 0 < t["policy_records"] < t["records"]
    ok(good, f"V1(b): training on data with value-only records runs (see {out}.log)")
    # init-seed: the same seed reproduces a run exactly (train.py alone does not seed torch).
    o1, o2 = work / "seedA", work / "seedB"
    for o in (o1, o2):
        shutil.rmtree(o, ignore_errors=True)
    run(base + ["--init-seed", 4], o1)
    run(base + ["--init-seed", 4], o2)
    ok(rows(o1 / "loss.jsonl") == rows(o2 / "loss.jsonl"), "--init-seed: two runs identical")
    # --prefetch 4: the same batches in the same order -> the same run, bit for bit.
    o3 = work / "prefetch"
    shutil.rmtree(o3, ignore_errors=True)
    run(base + ["--init-seed", 4, "--prefetch", 4], o3)
    ok(rows(o1 / "loss.jsonl") == rows(o3 / "loss.jsonl"), "--prefetch 4: loss.jsonl identical to serial")
    w1 = torch.load(o1 / "final.pt", weights_only=False)["model"]
    w3 = torch.load(o3 / "final.pt", weights_only=False)["model"]
    ok(all(torch.equal(w1[k], w3[k]) for k in w1), "--prefetch 4: final.pt identical to serial")
    # --device mps: runs, files hold CPU tensors, losses close to the cpu run's.
    if torch.backends.mps.is_available():
        o4 = work / "mps"
        shutil.rmtree(o4, ignore_errors=True)
        rc = run(base + ["--init-seed", 4, "--device", "mps"], o4)
        good = rc == 0 and (o4 / "final.pt").exists()
        if good:
            fin = torch.load(o4 / "final.pt", weights_only=False)
            st = torch.load(o4 / "train_state.pt", weights_only=False)
            good = all(v.device.type == "cpu" for v in fin["model"].values()) \
                and all(v.device.type == "cpu" for v in st["model"].values()) \
                and json.loads((o4 / "args.json").read_text())["args"]["device"] == "mps"
            r1, r4 = rows(o1 / "loss.jsonl")[-1], rows(o4 / "loss.jsonl")[-1]
            good = good and abs(r1["val_loss"] - r4["val_loss"]) < 0.05
        ok(good, f"--device mps runs, saves CPU tensors, val loss near cpu's (see {o4}.log)")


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
