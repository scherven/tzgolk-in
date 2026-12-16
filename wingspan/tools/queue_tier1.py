#!/usr/bin/env python3
"""Tier-1 offline experiments in plan order (IMPROVEMENT-PLAN.md §3 step 3),
stacked greedily: each experiment's baseline carries the flags kept so far,
so every row of the experiment log names what it was measured on top of.

    nohup python3 tools/queue_tier1.py > data/experiments/tier1.log 2>&1 &
    python3 tools/queue_tier1.py --status

Waits for --wait-for (default: the I4 arena queue's DONE, since both use every
core), then runs tools/ab_train.py once per experiment below on the frozen
rollout benchmark (data/bench/d_roll_v1), with --extra-eval (test CE with the
card embeddings x0.5, and on the low-overlap test subset). After each, the arm
with the best mean paired difference among those decided "keep" is the
candidate keeper; if none is kept the stack is unchanged.

Tier-2 search check (plan: "Loss alone never decides"), before a keeper joins
the stack: the keeper's and the baseline arm's seed-1 nets (exported by
ab_train --panel) play tools/arena_exp.py, candidate `mcts:200:KEEPER,mix=0.5`
vs baseline `mcts:200:BASE,mix=0.5`, 200 blocks, fixed seed (47). Rule,
pre-registered: kept only if the arena decision is not "drop" AND its utility
mean is >= 0.25; otherwise the experiment is recorded as "offline-only gain,
not kept" and the stack is unchanged.

After the four experiments:
  (a) leave-one-out: one ab_train run (OUT/LOO), arms "full" (the whole kept
      stack, the baseline) and "minus_NAME" (the stack without NAME's flags)
      for each kept change, same paired seeds; threshold value_ce:+0.005
      (removing a change should raise test value CE). Skipped if nothing was kept.
  (b) the reference net: the full stack's seed-1 final.pt (from the last
      experiment: its kept arm, else its baseline arm) copied to
      OUT/reference/ref.pt, exported with train/export.py to ref.safetensors and
      checked against Rust with train/parity.py (as ladder.py does) ->
      OUT/reference/parity.ok. Tier 2 (tools/queue_tier2.py) uses it.
Then OUT/DONE (the kept stack's flags).

State (stack, finished experiments, search checks, LOO, reference) is in
data/experiments/tier1/state.json; rerun the same command to resume (Ctrl-C
stops the running child, which saves; nothing finished is redone).
--no-search-check --no-loo --no-reference --no-extra-eval reproduce the
previous queue exactly (the same ab_train commands, nothing else).
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import explog  # noqa: E402

PY = os.environ.get("WINGSPAN_PYTHON", str(ROOT.parent / "rs" / "train" / ".venv" / "bin" / "python"))
BENCH = ROOT / "data" / "bench" / "d_roll_v1"
OUT = ROOT / "data" / "experiments" / "tier1"
STOP = {"n": 0}

# Shared by every arm: today's training settings (TRAINING.md / the all4 run),
# a window holding the whole 20k-game set, a 500-game early-stopping split.
COMMON = "--card-drop 0.5 --value-weight 0.5 --batch 512 --lr 3e-4 --wd 0.01 --width 256 --blocks 4 " \
         "--window-games 20000 --window 100000000 --log-every 100"

# (name, hypothesis, threshold, [arms]). The baseline arm is added in front.
EXPERIMENTS = [
    ("F1-dropout", "Rescaling card-dropout survivors removes the train/inference mismatch and lowers test value CE",
     "value_ce:-0.01", ["rescale:--drop-mode rescale", "random:--drop-mode random"]),
    ("V1c-early-stop", "Early stopping without the 25% floor, or per head, keeps a less-memorized value head",
     "value_ce:-0.01", ["nofloor:--early-floor 0", "perhead:--early-floor 0 --early-metric per-head"]),
    ("V1a-value-per-game", "Weighting the value loss per game (or K positions per game) reduces outcome memorization",
     "value_ce:-0.01", ["pergame:--value-per-game 1", "k16:--value-positions 16"]),
    ("I3-small-net", "A smaller net (width 128, 3 blocks) memorizes less and is no worse on test value CE",
     "value_ce:-0.005", ["w128b3:--width 128 --blocks 3"]),
]
LOO_THRESHOLD = "value_ce:0.005"
OFFLINE_ONLY = "offline-only gain, not kept"


def load_state() -> dict:
    try:
        return json.loads((OUT / "state.json").read_text())
    except (OSError, ValueError):
        return {"stack": [], "done": {}}


def save_state(st: dict) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    tmp = OUT / "state.json.tmp"
    tmp.write_text(json.dumps(st, indent=1))
    os.replace(tmp, OUT / "state.json")


def say(msg: str) -> None:
    print(f"{time.strftime('%F %T')} {msg}", flush=True)


def run(cmd: list, log: Path | None = None) -> int | None:
    """Run a child in its own session; on Ctrl-C pass SIGINT, wait, return None."""
    cmd = [str(c) for c in cmd]
    say("$ " + shlex.join(cmd))
    f = open(log, "a") if log else None
    p = subprocess.Popen(cmd, start_new_session=True, stdout=f, stderr=subprocess.STDOUT if f else None)
    while p.poll() is None:
        if STOP["n"]:
            p.send_signal(signal.SIGINT)
            p.wait()
            if f:
                f.close()
            return None
        time.sleep(2)
    if f:
        f.close()
    return p.returncode


def seed_dir(name: str, arm: str, seed: int) -> Path:
    return OUT / name / arm / f"s{seed}"


def ensure_net(name: str, arm: str, seed: int) -> Path | None:
    """The arm's exported seed net (ab_train --panel writes WORK/net.safetensors)."""
    w = seed_dir(name, arm, seed)
    net = w / "net.safetensors"
    if net.exists():
        return net
    if not (w / "final.pt").exists():
        say(f"{name}: no {w / 'final.pt'}")
        return None
    rc = run([PY, ROOT / "train" / "export.py", w / "final.pt", net, "--note", f"tier1 {name} {arm} s{seed}"],
             w / "export.log")
    return net if rc == 0 and net.exists() else None


def search_check(a, name: str, keeper: str, base_arm: str) -> dict | int:
    """Tier-2 arena of the keeper's net vs the baseline arm's net (both seed
    a.seeds[0]); the dict, or an exit code (130 stopped, 1 failed)."""
    s0 = a.seeds[0]
    kn, bn = ensure_net(name, keeper, s0), ensure_net(name, base_arm, s0)
    if STOP["n"]:
        return 130
    if kn is None or bn is None:
        return 1
    spec = lambda net: f"mcts:{a.search_sims}:{net},mix={a.search_mix}"
    sout = OUT / name / "search"
    cmd = [PY, ROOT / "tools" / "arena_exp.py", "--name", f"T1-{name}-search", "--baseline", spec(bn),
           "--arm", f"{keeper}={spec(kn)}", "--blocks", a.search_blocks, "--seed", a.search_seed,
           "--threads", a.threads, "--threshold", "utility>0", "--tier", "1-search",
           "--hypothesis", f"The Tier-1 keeper {name}:{keeper} also plays better under search "
                           f"(rule: kept only if not 'drop' and utility mean >= 0.25)",
           "--out", sout, "--arena", Path(a.bin_dir) / "arena"]
    rc = run(cmd)
    if rc is None:
        return 130
    try:
        s = json.loads((sout / f"{keeper}.summary.json").read_text())
    except (OSError, ValueError):
        say(f"{name}: search check gave no summary (exit {rc}); rerun to resume")
        return 1
    u = s.get("utility")
    passed = s.get("decision") != "drop" and u is not None and u >= 0.25
    return {"arena_decision": s.get("decision"), "utility": u, "utility_ci95": s.get("utility_ci95"),
            "win_share": s.get("win_share"), "blocks": s.get("blocks"), "seed": a.search_seed,
            "candidate": s.get("candidate"), "baseline": s.get("baseline"), "pass": passed,
            "rule": "kept only if arena decision != drop and utility mean >= 0.25", "summary": str(sout)}


def ab_cmd(a, bench: Path, name: str, hyp: str, thr: str, arm_list: list, stack: str) -> list:
    cmd = [PY, str(ROOT / "tools" / "ab_train.py"), "--name", name, "--data", str(bench / "train"),
           "--val-games", a.val_games, "--test-dir", str(bench / "test"), "--arms", *arm_list,
           "--seeds", *map(str, a.seeds), "--steps", str(a.steps), "--threads", str(a.threads),
           "--common", COMMON, "--threshold", thr, "--hypothesis", f"{hyp} (on top of: {stack or 'nothing'})",
           "--out", str(OUT / name), "--panel"]
    if a.extra_eval:
        cmd.append("--extra-eval")
    return cmd


def run_ab(cmd: list, name: str) -> dict | int:
    print(f"{time.strftime('%F %T')} {name}: {shlex.join(cmd)}", flush=True)
    p = subprocess.Popen(cmd, start_new_session=True)
    while p.poll() is None:
        if STOP["n"]:
            p.send_signal(signal.SIGINT)
            p.wait()
            print("stopped; rerun to resume", flush=True)
            return 130
        time.sleep(5)
    try:
        summ = json.loads((OUT / name / "summary.json").read_text())
    except (OSError, ValueError):
        print(f"{name}: no summary (exit {p.returncode}); rerun to resume", flush=True)
        return 1
    if any(r.get("decision") == "incomplete" for r in summ.get("arms", {}).values()):
        print(f"{name}: incomplete; rerun to resume", flush=True)
        return 1
    return summ


def kept_changes(st: dict) -> list[tuple[str, str, str]]:
    """(experiment, arm, flags) of every change in the stack, in stack order."""
    out = []
    for name, _, _, arms in EXPERIMENTS:
        d = st["done"].get(name) or {}
        if d.get("kept"):
            out.append((name, d["kept"], dict(x.split(":", 1) for x in arms)[d["kept"]]))
    return out


def leave_one_out(a, bench: Path, st: dict) -> int:
    if "loo" in st:
        return 0
    ks = kept_changes(st)
    if [f for _, _, f in ks] != st["stack"]:
        # Defensive: the stack must be exactly the kept flags in order.
        say(f"LOO: stack {st['stack']} does not match the kept changes {ks}; skipping")
        st["loo"] = {"skipped": "stack/kept mismatch"}
        save_state(st)
        return 0
    if not ks:
        st["loo"] = {"skipped": "nothing kept"}
        save_state(st)
        say("LOO: nothing kept; skipped")
        return 0
    full = " ".join(f for _, _, f in ks)
    arm_list = [f"full:{full}"] + [f"minus_{n}:{' '.join(f for m, _, f in ks if m != n)}" for n, _, _ in ks]
    cmd = ab_cmd(a, bench, "LOO", "Each kept change still helps on top of the others: removing it raises test value CE",
                 LOO_THRESHOLD, arm_list, full)
    summ = run_ab(cmd, "LOO")
    if isinstance(summ, int):
        return summ
    st["loo"] = {"threshold": LOO_THRESHOLD, "decisions": {k: v.get("decision") for k, v in summ["arms"].items()},
                 "value_ce_diff": {k: (v.get("diff", {}).get("value_ce") or {}).get("mean")
                                   for k, v in summ["arms"].items()}}
    save_state(st)
    say(f"LOO: {st['loo']['decisions']}")
    return 0


def reference(a, bench: Path, st: dict) -> int:
    if (st.get("reference") or {}).get("parity") == "ok":
        return 0
    last = EXPERIMENTS[-1][0]
    arm = (st["done"].get(last) or {}).get("kept") or "base"
    src = seed_dir(last, arm, a.seeds[0]) / "final.pt"
    d = OUT / "reference"
    d.mkdir(parents=True, exist_ok=True)
    pt, net = d / "ref.pt", d / "ref.safetensors"
    if not src.exists():
        say(f"reference: {src} missing")
        return 1
    if not pt.exists():
        tmp = d / "ref.pt.tmp"
        shutil.copy2(src, tmp)
        os.replace(tmp, pt)
    if not net.exists():
        rc = run([PY, ROOT / "train" / "export.py", pt, net, "--note", f"tier1 reference: {' '.join(st['stack']) or 'no flags'}"],
                 d / "reference.log")
        if rc is None:
            return 130
        if rc != 0 or not net.exists():
            say("reference: export failed")
            return 1
    rc = run([PY, ROOT / "train" / "parity.py", pt, net, bench / "test", "--k", 64,
              "--netcheck", Path(a.bin_dir) / "netcheck"], d / "reference.log")
    if rc is None:
        return 130
    if rc != 0:
        say("reference: Rust and PyTorch disagree on the exported net (parity.py); see reference.log")
        return 1
    (d / "parity.ok").write_text("ok\n")
    st["reference"] = {"pt": str(pt), "net": str(net), "from": str(src), "stack": list(st["stack"]), "parity": "ok"}
    save_state(st)
    if not st.get("reference_logged"):
        explog.append({"id": "T1-reference", "tier": "1", "hypothesis": "", "flag": " ".join(st["stack"]),
                       "baseline": "", "metric": "", "result": None, "ci": None, "threshold": "",
                       "decision": "reference net", "note": f"{net} (from {src}); parity ok",
                       "when": time.strftime("%Y-%m-%d %H:%M:%S"), **explog.provenance()})
        st["reference_logged"] = True
        save_state(st)
    say(f"reference: {net} (stack: {' '.join(st['stack']) or 'none'}), parity ok")
    return 0


def main() -> int:
    global OUT
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--wait-for", default=str(ROOT / "data" / "experiments" / "i4" / "DONE"))
    ap.add_argument("--seeds", nargs="+", type=int, default=[1, 2, 3])
    ap.add_argument("--steps", type=int, default=3000)
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--status", action="store_true")
    ap.add_argument("--bench", default=str(BENCH), help="benchmark dir with train/ and test/ (tests: a tiny one)")
    ap.add_argument("--out", default=None)
    ap.add_argument("--val-games", default="500")
    ap.add_argument("--bin-dir", default=str(ROOT / "target" / "release"), help="arena and netcheck")
    ap.add_argument("--no-extra-eval", dest="extra_eval", action="store_false")
    ap.add_argument("--no-search-check", dest="search_check", action="store_false")
    ap.add_argument("--no-loo", dest="loo", action="store_false")
    ap.add_argument("--no-reference", dest="reference", action="store_false")
    ap.add_argument("--search-sims", type=int, default=200)
    ap.add_argument("--search-mix", default="0.5")
    ap.add_argument("--search-blocks", type=int, default=200)
    ap.add_argument("--search-seed", type=int, default=47)
    a = ap.parse_args()
    if a.out:
        OUT = Path(a.out)
    bench = Path(a.bench)
    st = load_state()
    if a.status:
        print(json.dumps(st, indent=1))
        return 0
    signal.signal(signal.SIGINT, lambda *_: STOP.__setitem__("n", 1))
    while not Path(a.wait_for).exists() or not (bench / "DONE").exists():
        if STOP["n"]:
            return 130
        time.sleep(60)
    for name, hyp, thr, arms in EXPERIMENTS:
        if name in st["done"]:
            continue
        stack = " ".join(st["stack"])
        base_args = stack
        arm_list = [f"base:{base_args}"] + [f"{lab}:{(stack + ' ' + args).strip()}" for lab, args in (x.split(':', 1) for x in arms)]
        summ = run_ab(ab_cmd(a, bench, name, hyp, thr, arm_list, stack), name)
        if isinstance(summ, int):
            return summ
        arms_s = summ.get("arms", {})
        metric = thr.split(":")[0]
        kept = [(lab, r) for lab, r in arms_s.items() if r.get("decision") == "keep"]
        best = None
        if kept:
            best = min(kept, key=lambda kv: kv[1]["diff"][metric]["mean"] * (1 if float(thr.split(":")[1]) < 0 else -1))
        entry = {"kept": None, "decisions": {k: v.get("decision") for k, v in arms_s.items()}}
        if best and a.search_check:
            sc = search_check(a, name, best[0], "base")
            if isinstance(sc, int):
                if sc == 130:
                    print("stopped; rerun to resume", flush=True)
                return sc
            entry["offline_best"] = best[0]
            entry["search"] = sc
            if not sc["pass"]:
                entry["verdict"] = OFFLINE_ONLY
                say(f"{name}: {best[0]} won offline but not under search (utility {sc['utility']}, "
                    f"arena {sc['arena_decision']}): {OFFLINE_ONLY}")
                explog.append({"id": f"T1-{name}-{best[0]}-verdict", "tier": "1", "hypothesis": hyp,
                               "flag": dict(x.split(":", 1) for x in arms)[best[0]], "baseline": "base",
                               "metric": "search-check utility", "result": sc["utility"], "ci": sc["utility_ci95"],
                               "threshold": sc["rule"], "decision": OFFLINE_ONLY,
                               "when": time.strftime("%Y-%m-%d %H:%M:%S"), **explog.provenance()})
                best = None
        if best:
            entry["kept"] = best[0]
            st["stack"].append(dict(x.split(":", 1) for x in arms)[best[0]])
        st["done"][name] = entry
        save_state(st)
        print(f"{time.strftime('%F %T')} {name}: kept {best[0] if best else 'nothing'}; stack now: {' '.join(st['stack']) or '(empty)'}",
              flush=True)
    if a.loo:
        rc = leave_one_out(a, bench, st)
        if rc:
            return rc
    if a.reference:
        rc = reference(a, bench, st)
        if rc:
            return rc
    (OUT / "DONE").write_text(" ".join(st["stack"]) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
