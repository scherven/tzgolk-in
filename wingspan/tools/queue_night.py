#!/usr/bin/env python3
"""Hyperparameter queue for the night before the first full run (2026-12-02).
Nothing here starts a training run; results go to the experiment log.

Two processes, both resumable (rerun the same command; Ctrl-C loses nothing):

    nohup python3 tools/queue_night.py gpu >> data/experiments/night-gpu.log 2>&1 &
    nohup python3 tools/queue_night.py cpu >> data/experiments/night-cpu.log 2>&1 &

gpu (waits until queue_extra has made its last time calibration, so it cannot
disturb one; Apple GPU, 2-3 CPU threads, the speed worktree's train.py):
  N1-train   offline A/B on d_roll_v1, base = the Tier-1 stack. Arms, one knob
             each: steps, lr, weight decay, value weight, card dropout, batch,
             width/blocks; plus fewer games (5k, 10k: a data curve, never kept).
             Keep rule, stated before the run: ab_train "keep" on
             value_ce:-0.01 (all 3 paired seeds better) AND policy CE no more
             than 0.003 worse.
  N1-combo   the best keeper of each knob family, alone and all together, on
             fresh seeds 4-6. The winner = lowest mean value CE among arms that
             keep again (policy rule as above). Skipped if N1 kept nothing.

cpu (waits for queue_extra's DONE and the gpu DONE), fixed seed 43, 200 blocks,
confirmation seed 1047, threshold utility>0:
  N1-search  the N1 winner's net vs the same-seed base net (if there is one)
  N3-anchor  the reference net search vs mcts:200:rollout,greedy3=0 (time calibrated)
  D_g3       10k games by mcts:200:rollout,greedy3=0 (about the cost of the 20k
             random-playout games); data/bench/d_g3_v1
  N2-teacher nets trained on D_roll 20k / 10k, D_g3 10k, and both; then arenas of
             the D_g3 nets vs the D_roll-20k net
  N4-search  on top of queue_extra's best keeper (else mix 0.5) plus reuse=1 (kept in
             Tier 2), in both seats: the speed options (must not lose), c 0.5 / 2, fpu 0 / 0.2, sims 100 / 400 (scaling,
             not a keep), and the retuned gumbel / qnorm settings.
"""
from __future__ import annotations

import argparse
import json
import os
import shlex
import signal
import sys
import time
from pathlib import Path

import queue_tier2 as t2

ROOT = t2.ROOT
EXP = ROOT / "data.nosync" / "experiments"
BENCH = ROOT / "data.nosync" / "bench"
OUT = EXP / "night"
SPEED = Path.home() / "wingspan-speed" / "wingspan"
REF = EXP / "tier1" / "reference" / "ref.safetensors"
COMMON = ("--card-drop 0.5 --value-weight 0.5 --batch 512 --lr 3e-4 --wd 0.01 --window-games 20000 "
          "--window 100000000 --log-every 200 --drop-mode rescale --width 128 --blocks 3")
FAMILIES = {
    "steps": {"steps1500": "--steps 1500", "steps6000": "--steps 6000", "steps12000": "--steps 12000"},
    "lr": {"lr1e-4": "--lr 1e-4", "lr1e-3": "--lr 1e-3"},
    "wd": {"wd1e-3": "--wd 0.001", "wd0.1": "--wd 0.1"},
    "vw": {"vw0.25": "--value-weight 0.25", "vw1": "--value-weight 1.0"},
    "drop": {"drop0.3": "--card-drop 0.3", "drop0.7": "--card-drop 0.7"},
    "batch": {"batch2048": "--batch 2048"},
    "arch": {"w64b2": "--width 64 --blocks 2", "w96b2": "--width 96 --blocks 2", "w192b3": "--width 192 --blocks 3"},
    "data": {"games5k": "--window-games 5000", "games10k": "--window-games 10000"},
}
POLICY_TOL = 0.003
say = t2.say


def wait(cond) -> bool:
    while not cond():
        if t2.STOP["n"]:
            return False
        time.sleep(30)
    return True


def ab(q, name: str, arms: list[str], seeds: list[int], hyp: str) -> dict | None:
    out = OUT / name
    rc = q.run([t2.PY, SPEED / "tools" / "ab_train.py", "--name", name, "--data", BENCH / "d_roll_v1" / "train",
                "--test-dir", BENCH / "d_roll_v1" / "test", "--arms", *arms, "--seeds", *seeds, "--steps", 3000,
                "--threads", 2, "--device", "mps", "--prefetch", 4, "--common", COMMON, "--threshold", "value_ce:-0.01",
                "--hypothesis", hyp, "--no-score-baseline", "--explog", EXP / "log.jsonl", "--out", out])
    if rc != 0:
        say(f"{name}: ab_train exit {rc}")
        return None
    return json.loads((out / "summary.json").read_text())["arms"]


def mean_diff(r: dict, metric: str) -> float | None:
    return (r["diff"].get(metric) or {}).get("mean")


def keeps(arms: dict) -> dict:
    """{arm: value CE difference} for arms passing the keep rule."""
    out = {}
    for n, r in arms.items():
        v, p = mean_diff(r, "value_ce"), mean_diff(r, "policy_ce")
        if r["decision"] == "keep" and v is not None and p is not None and p <= POLICY_TOL:
            out[n] = v
    return out


def export(q, src: Path) -> Path | None:
    net = src / "net.safetensors"
    if not net.exists() and q.run([t2.PY, SPEED / "train" / "export.py", src / "final.pt", net, "--note", str(src)]) != 0:
        return None
    return net


def gpu(q) -> int:
    def calibrated():
        try:
            st = json.loads((EXP / "tier2x" / "state.json").read_text())
        except (OSError, ValueError):
            return False
        return "T2x-playout" in st.get("calib", {}) or (EXP / "tier2x" / "DONE").exists()
    if not wait(calibrated):
        return 130
    flags = {n: f for fam in FAMILIES.values() for n, f in fam.items()}
    arms = ab(q, "N1-train", ["base:"] + [f"{n}:{f}" for n, f in flags.items()], [1, 2, 3],
              "One training knob changed from the Tier-1 stack lowers test value CE")
    if arms is None:
        return 130 if t2.STOP["n"] else 1
    k = keeps(arms)
    best = {}
    for fam, d in FAMILIES.items():
        c = {n: k[n] for n in d if n in k and fam != "data"}
        if c:
            best[fam] = min(c, key=c.get)
    say(f"N1 keepers {k}; best per family {best}")
    res = {"keepers": k, "best_per_family": best, "winner": None}
    if best:
        sel = ["base:"] + [f"{n}:{flags[n]}" for n in best.values()]
        if len(best) > 1:
            sel.append("all:" + " ".join(flags[n] for n in best.values()))
        c = ab(q, "N1-combo", sel, [4, 5, 6], "The kept knobs help on fresh seeds, alone and together")
        if c is None:
            return 130 if t2.STOP["n"] else 1
        kc = keeps(c)
        res["confirmed"] = kc
        if kc:
            res["winner"] = min(kc, key=kc.get)
            res["winner_flags"] = {**{n: flags[n] for n in best.values()},
                                   "all": " ".join(flags[n] for n in best.values())}[res["winner"]]
            for arm in ("base", res["winner"]):
                if export(q, OUT / "N1-combo" / arm / "s4") is None:
                    return 1
    (OUT / "gpu.json").write_text(json.dumps(res, indent=1))
    (OUT / "gpu.DONE").write_text("ok\n")
    say(f"gpu stage done: winner {res['winner']}")
    return 0


def arena(q, name: str, base: str, arms: list[tuple[str, str]], hyp: str) -> int:
    d = OUT / "arena" / name
    cmd = [t2.PY, ROOT / "tools" / "arena_exp.py", "--name", name, "--baseline", base]
    for label, s in arms:
        cmd += ["--arm", f"{label}={s}"]
    cmd += ["--blocks", 200, "--seed", 43, "--threads", 12, "--threshold", "utility>0", "--hypothesis", hyp,
            "--confirm-seed", 1047, "--out", d, "--arena", OUT / "bin" / "arena"]
    rc = q.run(cmd)
    return 130 if rc is None else rc


def cpu(q) -> int:
    if not wait(lambda: (EXP / "tier2x" / "DONE").exists() and (OUT / "gpu.DONE").exists()):
        return 130
    fails = []

    def step(name, rc):
        if rc == 130:
            raise KeyboardInterrupt
        if rc:
            say(f"{name}: exit {rc}; going on")
            fails.append(name)

    try:
        g = json.loads((OUT / "gpu.json").read_text())
        if g.get("winner"):
            w, b = (OUT / "N1-combo" / x / "s4" / "net.safetensors" for x in (g["winner"], "base"))
            step("N1-search", arena(q, "N1-search", t2.spec(200, b, mix=0.5), [(g["winner"], t2.spec(200, w, mix=0.5))],
                                    "The offline training winner also plays better"))
        step("N3-anchor", q.group("N3-anchor", "mcts:200:rollout,greedy3=0", [("ref", 200, REF, {"mix": 0.5})],
                                  "The net search beats the strongest rollout agent"))
        # Greedy3 teacher data (make_bench resumes; its SIGINT handling is selfplay's).
        if not (BENCH / "d_g3_v1" / "DONE").exists():
            rc = q.run([ROOT / "tools" / "make_bench.sh", "d_g3_v1", "mcts:200:rollout,greedy3=0", 10000, 0, 0.25])
            step("D_g3", 130 if rc is None else rc)
        if (BENCH / "d_g3_v1" / "DONE").exists():
            g3, roll = BENCH / "d_g3_v1" / "train", BENCH / "d_roll_v1" / "train"
            c = ab(q, "N2-teacher", ["base:", "roll10k:--window-games 10000", f"g3_10k:--replay {g3}",
                                     f"both:--replay {g3} {roll} --window-games 40000"], [1, 2, 3],
                   "Diagnostic (test set is random-playout games); the arenas decide: greedy3 teacher games train a stronger net")
            if c is None and t2.STOP["n"]:
                raise KeyboardInterrupt
            nets = {x: export(q, OUT / "N2-teacher" / x / "s1") for x in ("base", "g3_10k", "both")} if c else {}
            if nets and all(nets.values()):
                step("N2-teacher", arena(q, "N2-teacher", t2.spec(200, nets["base"], mix=0.5),
                                         [(x, t2.spec(200, nets[x], mix=0.5)) for x in ("g3_10k", "both")],
                                         "Nets trained on greedy3 teacher games play better than the random-playout ones"))
            else:
                fails.append("N2-teacher")
        # Search knobs on the best leaf setting queue_extra kept.
        x = json.loads((EXP / "tier2x" / "state.json").read_text()).get("done", {})
        kept = [(v["utility"], n) for gr in x.values() for n, v in gr["arms"].items() if v.get("decision") == "keep"]
        opts = {"mix0.75": "mix=0.75", "mix1": "mix=1", "mix0.5-greedy3": "mix=0.5,greedy3=0"}
        o = (opts[max(kept)[1]] if kept else "mix=0.5") + ",reuse=1"
        say(f"N4 base options: {o}")
        S = lambda sims, e="": f"mcts:{sims}:{REF},{o}" + (f",{e}" if e else "")
        step("N4-search", arena(q, "N4-search", S(200), [
            ("speed", S(200, "blas=1,fastdet=1")), ("c2", S(200, "c=2")), ("c0.5", S(200, "c=0.5")),
            ("fpu0", S(200, "fpu=0")), ("fpu0.2", S(200, "fpu=0.2")), ("sims100", S(100)), ("sims400", S(400)),
            ("gumbel16-tuned", S(200, "gumbel=16,cscale=0.1,gnoise=0")),
            ("gumbel4-tuned", S(200, "gumbel=4,cscale=0.1,gnoise=0")),
            ("qnorm-c25", S(200, "qnorm=1,c=25"))],
            f"Search knobs at equal sims on top of {o}; sims arms measure scaling, the speed arm must not lose"))
    except KeyboardInterrupt:
        say("stopped; rerun to resume")
        return 130
    (OUT / "cpu.DONE").write_text(("ok" if not fails else "failed: " + ", ".join(fails)) + "\n")
    say(f"cpu stage done; failures: {fails or 'none'}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("stage", choices=["gpu", "cpu"])
    a = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    # queue_tier2.Q wants these.
    a.out, a.bin_dir, a.blocks, a.seed, a.confirm_seed = str(OUT / "calibrated"), str(OUT / "bin"), 200, 43, 1047
    a.threads, a.calib_decisions, a.time_tol, a.sims = 12, 300, 0.10, 200
    signal.signal(signal.SIGINT, lambda *_: t2.STOP.__setitem__("n", 1))
    return {"gpu": gpu, "cpu": cpu}[a.stage](t2.Q(a))


if __name__ == "__main__":
    sys.exit(main())
