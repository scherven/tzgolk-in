#!/usr/bin/env python3
"""Tier-1 offline A/B harness (IMPROVEMENT-PLAN.md §2): train every arm on the
same frozen data with paired seeds, score each final net on a held-out test
split, and decide against a threshold stated in advance.

    python tools/ab_train.py --name F1-rescale --data data/bench/d_roll_v1/train \\
        --val-games 500 --test-dir data/bench/d_roll_v1/test \\
        --arms "base:" "rescale:--drop-mode rescale" --seeds 1 2 3 --steps 3000 \\
        --threshold value_ce:-0.01 [--threads 4] [--common "--card-drop 0.5 --window 10000000"]
        [--out data/experiments/ab/NAME] [--panel [--panel-blocks 200]] [--hypothesis TEXT]
        [--device cpu|mps] [--prefetch N]

Arms are "NAME:TRAIN.PY ARGS"; the first arm is the baseline. Each (arm, seed)
runs `train.py --seed S --init-seed S` (same init and batch order across arms
for a seed, as far as the arm's flag allows) in OUT/ARM/sS, with --common
before the arm's own args (so an arm can override them). Runs are seed-major
(all arms of seed 1 first), skipped when finished, and train.py resumes an
interrupted one: rerun the same command after Ctrl-C (once: the running
train.py saves and exits; the harness then stops).

--device mps (train.py --device mps: training and test eval on the Apple GPU)
and --prefetch N (train.py --prefetch N) are passed to every train.py run only
when given, and recorded in OUT/config.json only when given. mps runs are not
bit-identical to cpu runs, so keep one device within an experiment.

Test metrics (train.py --test-dir, WORK/test.json): policy_ce, policy_acc,
value_ce, score_mse, plus two references for value CE: value_ce_uniform
(= mean ln players) and a score-only logistic model (softmax over seats of
w[round] * public score + seat bias, fitted on --data training games, scored on
the same test records; OUT/score_baseline.json).

--extra-eval (off by default; outputs without it are unchanged) adds, per
run, evaluation-only metrics from the final weights (WORK/test_extra.json):
  value_ce_cards_x0_5 / policy_ce_cards_x0_5   the test split with the summed
      card embedding scaled x0.5 (plan F1 attribution: does a net trained with
      plain card dropout do better on test with the card signal halved?)
  value_ce_low_overlap / policy_ce_low_overlap  the low-overlap test subset
      (plan "Leakage"): a test game's card-overlap score is the mean, over the
      distinct card identities in its records, of the fraction of TRAINING
      games (--data, uid % 20 != 0) containing that card; the subset is the
      games scoring <= the --overlap-quantile (0.25: lowest quartile) quantile.
      OUT/overlap.json holds every score, the cut and the subset's uids.
They are summarized and paired like the other metrics.

--threshold METRIC:DELTA, pre-registered. DELTA < 0: lower is better and an arm
is kept if every paired difference (arm - baseline) is < 0 and their mean is
<= DELTA; DELTA > 0: higher is better, all > 0 and mean >= DELTA. Decisions:
keep / no-gain (mean misses DELTA) / mixed-sign / panel-regressed (with
--panel: raw-policy utility vs random fell by more than the 95% CIs allow).

Writes OUT/summary.json and OUT/summary.md, and appends one row per arm (the
baseline as "baseline") to the experiment log (tools/explog.py; --explog to
redirect, --no-log to skip) once every run is finished; rows are not
duplicated on reruns.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import shlex
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
sys.path.insert(0, str(ROOT / "train"))
import explog  # noqa: E402

PY = sys.executable
TRAIN = ROOT / "train" / "train.py"
EXPORT = ROOT / "train" / "export.py"
PANEL = ROOT / "tools" / "panel.py"
METRICS = ["value_ce", "policy_ce", "policy_acc", "score_mse", "loss", "value_ce_minus_score"]
# --extra-eval: the same test split with every card embedding row x0.5 (F1 size
# check), and the low-overlap test subset (plan "Leakage").
EXTRA = ["value_ce_cards_x0_5", "policy_ce_cards_x0_5", "value_ce_low_overlap", "policy_ce_low_overlap"]
# Two-sided 95% t quantiles by degrees of freedom.
T95 = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228}


class Interrupted(Exception):
    pass


def write_json(path: Path, obj):
    tmp = path.with_name(path.name + f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(obj, indent=1, default=str))
    os.replace(tmp, path)


def run_child(cmd: list, log: Path) -> int:
    """Run a child to completion. Ctrl-C reaches the child too (same process
    group); we keep waiting so it can save its state, then stop."""
    print("ab: " + " ".join(map(str, cmd)), flush=True)
    interrupted = False
    with open(log, "a") as f:
        p = subprocess.Popen(list(map(str, cmd)), stdout=f, stderr=subprocess.STDOUT)
        while True:
            try:
                rc = p.wait()
                break
            except KeyboardInterrupt:
                interrupted = True
                print("ab: interrupt; waiting for the child to save (again to abort it)", flush=True)
    if interrupted or rc == 130:
        raise Interrupted
    return rc


# ---------------------------------------------------------------- score-only baseline

def pubscore_index(schema: dict) -> list[int] | None:
    """Dense offsets of the five seats' public score (the only features with
    scale 1/64 that repeat at the per-seat stride)."""
    import numpy as np
    s = np.array(schema["encoder"]["scales"])
    idx = np.nonzero(np.isclose(s, 1 / 64))[0]
    for i in range(len(idx) - 4):
        d = np.diff(idx[i:i + 5])
        if (d == d[0]).all() and d[0] > 0:
            return [int(x) for x in idx[i:i + 5]]
    return None


def score_features(b: dict, pub: list[int]):
    import numpy as np
    import torch
    dense = b["dense"]
    sc = dense[:, pub].astype(np.float32) / 10.0  # public score per relative seat, in tens of points
    rnd = dense[:, 0:5].argmax(axis=1)            # G_ROUND one-hot
    return torch.from_numpy(sc), torch.from_numpy(rnd.astype(np.int64))


def score_logits(params, sc, rnd):
    return params["w"][rnd][:, None] * sc + params["c"][None, :]


def fit_score_baseline(data: list, test: list, test_games: int, beta: float, temp: float, n_fit: int = 50_000) -> dict:
    """Softmax over seats of w[round] * public score + seat bias, fitted on
    training games of `data`, scored on the test records."""
    import numpy as np
    import torch
    import torch.nn.functional as F
    from replay import Window
    from train import utility_target
    win = Window([Path(d) for d in data], 1 << 62)
    pub = pubscore_index(win.schema)
    if pub is None:
        return {"error": "public-score features not found in the schema"}
    b = win.sample(np.random.default_rng(777), min(n_fit, win.n))
    sc, rnd = score_features(b, pub)
    u, seats = utility_target(b, beta, temp)
    params = {"w": torch.zeros(5, requires_grad=True), "c": torch.zeros(5, requires_grad=True)}
    opt = torch.optim.LBFGS(list(params.values()), max_iter=200, line_search_fn="strong_wolfe")

    def ce(params, sc, rnd, u, seats):
        lg = score_logits(params, sc, rnd).masked_fill(~seats, -1e9)
        return -(u * F.log_softmax(lg, dim=1).masked_fill(~seats, 0)).sum(dim=1)

    def closure():
        opt.zero_grad()
        loss = ce(params, sc, rnd, u, seats).mean()
        loss.backward()
        return loss
    opt.step(closure)
    tw = Window([Path(d) for d in test], 1 << 62)
    idx = tw.game_rows(tw.pick_games(test_games, holdout=None)) if test_games > 0 else np.arange(tw.n)
    tot, n = 0.0, 0
    with torch.no_grad():
        fit_ce = ce(params, sc, rnd, u, seats).mean().item()
        for i in range(0, len(idx), 4096):
            bt = tw.parse(tw.rows(idx[i:i + 4096]))
            s2, r2 = score_features(bt, pub)
            u2, m2 = utility_target(bt, beta, temp)
            tot += ce(params, s2, r2, u2, m2).sum().item()
            n += len(r2)
    return {"value_ce": tot / max(1, n), "fit_ce": fit_ce, "records": n, "fit_records": len(rnd),
            "w_round": params["w"].tolist(), "seat_bias": params["c"].tolist(), "pubscore_index": pub}


# ---------------------------------------------------------------- summary

def stats(xs: list[float]) -> dict:
    n = len(xs)
    m = sum(xs) / n
    if n < 2:
        return {"mean": m, "ci95": None, "n": n}
    sd = math.sqrt(sum((x - m) ** 2 for x in xs) / (n - 1))
    return {"mean": m, "ci95": T95.get(n - 1, 1.96) * sd / math.sqrt(n), "sd": sd, "n": n}


def parse_threshold(s: str) -> tuple[str, float]:
    m, d = s.rsplit(":", 1)
    return m, float(d)


def decide(diffs: list[float], delta: float) -> str:
    if not diffs:
        return "incomplete"
    mean = sum(diffs) / len(diffs)
    if delta < 0 or (delta == 0 and mean < 0):
        same = all(d < 0 for d in diffs)
        beats = mean <= delta
    else:
        same = all(d > 0 for d in diffs)
        beats = mean >= delta
    if not same:
        return "mixed-sign"
    return "keep" if beats else "no-gain"


def metric_list(a) -> list[str]:
    return METRICS + (EXTRA if getattr(a, "extra_eval", False) else [])


def summarize(a, arms, results: dict, baseline: dict | None, panels: dict, overlap: dict | None = None) -> dict:
    metric, delta = parse_threshold(a.threshold)
    base = arms[0][0]
    out = {"name": a.name, "threshold": a.threshold, "baseline_arm": base, "seeds": a.seeds,
           "score_baseline": baseline, "arms": {}}
    if overlap is not None:
        out["extra_eval"] = True
        out["low_overlap"] = {k: v for k, v in overlap.items() if k not in ("uids", "scores")}
    for name, extra in arms:
        r = {"args": extra, "per_seed": {}, "metrics": {}, "diff": {}}
        for s in a.seeds:
            t = results.get((name, s))
            if t:
                r["per_seed"][s] = t
        for m in metric_list(a):
            vals = [r["per_seed"][s][m] for s in a.seeds if s in r["per_seed"] and m in r["per_seed"][s]]
            if vals:
                r["metrics"][m] = stats(vals)
            if name != base:
                paired = [r["per_seed"][s][m] - results[(base, s)][m] for s in a.seeds
                          if s in r["per_seed"] and results.get((base, s)) and m in r["per_seed"][s]]
                if paired:
                    st = stats(paired)
                    st["per_seed"] = paired
                    st["same_sign"] = all(x < 0 for x in paired) or all(x > 0 for x in paired)
                    r["diff"][m] = st
        if name in panels:
            r["panel"] = panels[name]
        complete = len(r["per_seed"]) == len(a.seeds) and all(results.get((base, s)) for s in a.seeds)
        if name == base:
            r["decision"] = "baseline"
        elif not complete:
            r["decision"] = "incomplete"
        else:
            r["decision"] = decide(r["diff"].get(metric, {}).get("per_seed", []), delta)
            pb, pa = panels.get(base), panels.get(name)
            if r["decision"] == "keep" and pb and pa and pb.get("utility_mean") is not None and pa.get("utility_mean") is not None:
                slack = math.hypot(pb.get("utility_ci95") or 0, pa.get("utility_ci95") or 0)
                if pa["utility_mean"] < pb["utility_mean"] - slack:
                    r["decision"] = "panel-regressed"
        out["arms"][name] = r
    return out


def markdown(s: dict) -> str:
    metric, delta = parse_threshold(s["threshold"])
    lines = [f"# {s['name']}", "",
             f"Baseline arm `{s['baseline_arm']}`, seeds {s['seeds']}, threshold `{s['threshold']}` (pre-registered).", ""]
    sb = s.get("score_baseline") or {}
    if "value_ce" in sb:
        lines += [f"References: score-only logistic value CE {sb['value_ce']:.4f} on {sb['records']} test records.", ""]
    mets = METRICS + (EXTRA if s.get("extra_eval") else [])
    lo = s.get("low_overlap")
    if lo:
        lines += [f"Low-overlap subset: {lo['subset_games']} of {lo['test_games']} test games (card-overlap score <= "
                  f"{lo['cut']:.4f}, the {lo['quantile']:g} quantile; {lo['definition']}).", ""]
    lines += ["| arm | " + " | ".join(mets) + " | decision |", "|---" * (len(mets) + 2) + "|"]
    for name, r in s["arms"].items():
        cells = []
        for m in mets:
            v = r["metrics"].get(m)
            c = f"{v['mean']:.4f}" if v else ""
            d = r["diff"].get(m)
            if d:
                ci = f" ± {d['ci95']:.4f}" if d.get("ci95") is not None else ""
                c += f" (Δ {d['mean']:+.4f}{ci}{'' if d['same_sign'] else ', mixed'})"
            cells.append(c)
        lines.append(f"| {name} | " + " | ".join(cells) + f" | {r['decision']} |")
    lines += ["", f"Per-seed paired differences in `{metric}` (arm - baseline):", ""]
    for name, r in s["arms"].items():
        d = r["diff"].get(metric)
        if d:
            lines.append(f"- {name}: " + ", ".join(f"{x:+.4f}" for x in d["per_seed"]))
    if any("panel" in r for r in s["arms"].values()):
        lines += ["", "Raw policy vs random (panel, first seed): utility mean ± 95% CI", ""]
        for name, r in s["arms"].items():
            p = r.get("panel")
            if p and p.get("utility_mean") is not None:
                lines.append(f"- {name}: {p['utility_mean']:.4f} ± {p.get('utility_ci95') or float('nan'):.4f} "
                             f"(win share {p.get('win_share')})")
    return "\n".join(lines) + "\n"


# ---------------------------------------------------------------- extra evaluation

def load_overlap(a, out: Path) -> dict:
    """OUT/overlap.json: the low-overlap test subset (replay.low_overlap_games),
    computed once from the training data's card rows."""
    p = out / "overlap.json"
    if p.exists():
        ov = json.loads(p.read_text())
        if ov.get("quantile") == a.overlap_quantile and ov.get("test_games_arg") == a.test_games:
            return ov
    from replay import low_overlap_games
    print("ab: computing the low-overlap test subset", flush=True)
    ov = low_overlap_games(a.data, a.test_dir, a.overlap_quantile, a.test_games)
    ov["test_games_arg"] = a.test_games
    write_json(p, ov)
    print(f"ab: low-overlap subset {ov['subset_games']}/{ov['test_games']} test games (score <= {ov['cut']:.4f})",
          flush=True)
    return ov


def extra_eval(a, w: Path, overlap: dict) -> dict:
    """WORK/test_extra.json (cached): the run's final weights on the test split
    with every card embedding row x0.5 (F1: does a net trained with plain
    dropout do better with the card signal halved?) and on the low-overlap
    subset. Evaluation only; the run itself is untouched."""
    p = w / "test_extra.json"
    key = {"cut": overlap["cut"], "subset_games": overlap["subset_games"], "test_games": a.test_games}
    if p.exists():
        d = json.loads(p.read_text())
        if d.get("key") == key:
            return d["metrics"]
    import torch
    from model import WingspanNet
    from train import test_eval
    torch.set_num_threads(a.threads)
    fin = torch.load(w / "final.pt", weights_only=False)
    model = WingspanNet(fin["schema"], **fin["arch"])
    model.load_state_dict(fin["model"])
    half = test_eval(model, a.test_dir, a.beta, a.temp, a.test_games, card_scale=0.5)
    low = test_eval(model, a.test_dir, a.beta, a.temp, a.test_games, uids=overlap["uids"])
    m = {"value_ce_cards_x0_5": half["value_ce"], "policy_ce_cards_x0_5": half["policy_ce"],
         "value_ce_low_overlap": low["value_ce"], "policy_ce_low_overlap": low["policy_ce"],
         "low_overlap_games": low["games"], "low_overlap_records": low["records"]}
    write_json(p, {"metrics": m, "key": key, "cards_x0_5": half, "low_overlap": low})
    print(f"ab: {w}: cards x0.5 value CE {m['value_ce_cards_x0_5']:.4f}; low-overlap value CE "
          f"{m['value_ce_low_overlap']:.4f} ({low['games']} games)", flush=True)
    return m


# ---------------------------------------------------------------- main

def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--name", required=True)
    ap.add_argument("--data", nargs="+", required=True, help="training replay dirs (newest first)")
    ap.add_argument("--val-games", type=int, default=500)
    ap.add_argument("--test-dir", nargs="+", required=True)
    ap.add_argument("--test-games", type=int, default=0, help="0: every test game")
    ap.add_argument("--arms", nargs="+", required=True, help='"NAME:TRAIN ARGS"; the first is the baseline')
    ap.add_argument("--seeds", nargs="+", type=int, default=[1, 2, 3])
    ap.add_argument("--steps", type=int, default=3000)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--device", choices=["cpu", "mps"], default="cpu", help="train.py --device (mps: Apple GPU)")
    ap.add_argument("--prefetch", type=int, default=0, help="train.py --prefetch N (0: off)")
    ap.add_argument("--common", default="", help="train.py args for every arm (before the arm's own)")
    ap.add_argument("--threshold", default="value_ce:-0.01", help="METRIC:DELTA, pre-registered")
    ap.add_argument("--hypothesis", default="")
    ap.add_argument("--out", default=None)
    ap.add_argument("--panel", action="store_true", help="raw policy vs random per arm (first seed)")
    ap.add_argument("--panel-blocks", type=int, default=200)
    ap.add_argument("--panel-seed", type=int, default=5)
    ap.add_argument("--no-score-baseline", action="store_true")
    ap.add_argument("--explog", default=None, help="experiment log file (default tools/explog.py's)")
    ap.add_argument("--no-log", action="store_true")
    ap.add_argument("--beta", type=float, default=0.3)
    ap.add_argument("--temp", type=float, default=8.0)
    ap.add_argument("--extra-eval", action="store_true",
                    help="also score every run with card embeddings x0.5 and on the low-overlap test subset "
                         "(WORK/test_extra.json; OUT/overlap.json)")
    ap.add_argument("--overlap-quantile", type=float, default=0.25)
    a = ap.parse_args()
    if a.explog:
        explog.LOG = Path(a.explog)
    metric, _ = parse_threshold(a.threshold)
    if metric not in metric_list(a):
        raise SystemExit(f"--threshold metric must be one of {metric_list(a)}")
    arms = []
    for spec in a.arms:
        name, _, extra = spec.partition(":")
        if not name or any(n == name for n, _ in arms):
            raise SystemExit(f"bad or duplicate arm {spec!r}")
        arms.append((name, extra.strip()))
    out = Path(a.out or ROOT / "data" / "experiments" / "ab" / a.name)
    out.mkdir(parents=True, exist_ok=True)
    cfg_path = out / "config.json"
    cfg = {k: v for k, v in vars(a).items() if k not in ("panel", "panel_blocks", "panel_seed", "no_log", "explog",
                                                         "hypothesis", "threshold", "extra_eval", "overlap_quantile")}
    # New keys only when set, so an existing OUT's config.json still matches.
    if a.device == "cpu":
        cfg.pop("device")
    if not a.prefetch:
        cfg.pop("prefetch")
    if cfg_path.exists():
        old = json.loads(cfg_path.read_text())
        if old.get("config") != cfg:
            print("ab: warning: arguments differ from the first invocation in this OUT (see config.json); "
                  "finished runs are reused as they are", flush=True)
    else:
        write_json(cfg_path, {"config": cfg, "threshold": a.threshold, "hypothesis": a.hypothesis,
                              "provenance": explog.provenance(), "when": time.strftime("%Y-%m-%d %H:%M:%S")})

    try:
        baseline = None
        bpath = out / "score_baseline.json"
        if not a.no_score_baseline:
            if bpath.exists():
                baseline = json.loads(bpath.read_text())
            else:
                print("ab: fitting the score-only value baseline", flush=True)
                import torch
                torch.set_num_threads(a.threads)
                baseline = fit_score_baseline(a.data, a.test_dir, a.test_games, a.beta, a.temp)
                write_json(bpath, baseline)
                if "value_ce" in baseline:
                    print(f"ab: score-only value CE {baseline['value_ce']:.4f} on {baseline['records']} test records",
                          flush=True)

        results: dict = {}
        overlap = None
        for s in a.seeds:
            for name, extra in arms:
                w = out / name / f"s{s}"
                w.mkdir(parents=True, exist_ok=True)
                tj = w / "test.json"
                if not tj.exists():
                    cmd = [PY, TRAIN, "--replay", *a.data, "--out", w, "--steps", a.steps, "--seed", s,
                           "--init-seed", s, "--threads", a.threads, "--val-games", a.val_games,
                           "--test-dir", *a.test_dir, "--test-games", a.test_games,
                           "--beta", a.beta, "--temp", a.temp,
                           *(["--device", a.device] if a.device != "cpu" else []),
                           *(["--prefetch", a.prefetch] if a.prefetch else []),
                           *shlex.split(a.common), *shlex.split(extra)]
                    rc = run_child(cmd, w / "train.log")
                    if rc != 0 or not tj.exists():
                        print(f"ab: {name} seed {s} failed (rc {rc}); see {w / 'train.log'}", flush=True)
                        continue
                t = json.loads(tj.read_text())["test"]
                if baseline and "value_ce" in baseline:
                    t["value_ce_minus_score"] = t["value_ce"] - baseline["value_ce"]
                if a.extra_eval:
                    if overlap is None:
                        overlap = load_overlap(a, out)
                    t.update(extra_eval(a, w, overlap))
                results[(name, s)] = t
                print(f"ab: {name} seed {s}: value CE {t['value_ce']:.4f} policy CE {t['policy_ce']:.4f} "
                      f"acc {t['policy_acc']:.3f}", flush=True)

        panels: dict = {}
        if a.panel:
            s = a.seeds[0]
            for name, _ in arms:
                w = out / name / f"s{s}"
                if not (w / "final.pt").exists():
                    continue
                net = w / "net.safetensors"
                if not net.exists():
                    if run_child([PY, EXPORT, w / "final.pt", net, "--note", f"ab {a.name} {name} s{s}"],
                                 w / "panel.log") != 0:
                        continue
                pj = w / "panel.json"
                if not pj.exists():
                    if run_child([PY, PANEL, "--net", net, "--out", pj, "--blocks", a.panel_blocks,
                                  "--threads", a.threads, "--seed", a.panel_seed], w / "panel.log") != 0:
                        continue
                panels[name] = json.loads(pj.read_text()).get("vs_random")
    except (Interrupted, KeyboardInterrupt):
        print("ab: stopped; rerun the same command to continue", flush=True)
        return 130

    summ = summarize(a, arms, results, baseline, panels, overlap if a.extra_eval else None)
    summ["provenance"] = explog.provenance()
    summ["when"] = time.strftime("%Y-%m-%d %H:%M:%S")
    write_json(out / "summary.json", summ)
    (out / "summary.md").write_text(markdown(summ))
    print(markdown(summ), flush=True)

    complete = all(r["decision"] != "incomplete" for r in summ["arms"].values())
    if a.no_log or not complete:
        if not complete:
            print("ab: some runs are unfinished; experiment log not written", flush=True)
        return 0
    logged_path = out / "logged.json"
    logged = json.loads(logged_path.read_text()) if logged_path.exists() else {}
    base = arms[0][0]
    for name, r in summ["arms"].items():
        key = hashlib.sha256(json.dumps([r["per_seed"], r.get("panel"), a.threshold], sort_keys=True,
                                        default=str).encode()).hexdigest()[:16]
        if logged.get(name) == key:
            continue
        d = r["diff"].get(metric) or {}
        m = r["metrics"].get(metric) or {}
        row = {"id": f"{a.name}:{name}", "tier": "1", "hypothesis": a.hypothesis, "flag": r["args"],
               "baseline": base if name != base else "", "metric": f"test {metric}" + (" (arm - baseline)" if name != base else ""),
               "result": d.get("mean") if name != base else m.get("mean"),
               "ci": d.get("ci95") if name != base else m.get("ci95"),
               "threshold": a.threshold, "decision": r["decision"], "n": len(a.seeds),
               "note": f"paired seeds {a.seeds}, {a.steps} steps; summary {out / 'summary.json'}",
               "per_seed": d.get("per_seed") if name != base else [r["per_seed"][s][metric] for s in a.seeds],
               "panel_utility": (r.get("panel") or {}).get("utility_mean"),
               "when": time.strftime("%Y-%m-%d %H:%M:%S")}
        row.update(explog.provenance())
        explog.append(row)
        logged[name] = key
        write_json(logged_path, logged)
    print(f"ab: experiment log rows appended to {explog.LOG}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
