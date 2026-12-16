#!/usr/bin/env python3
"""Tier-2 fixed-net arenas (IMPROVEMENT-PLAN.md §3 step 4), queued after Tier 1.

    nohup python3 tools/queue_tier2.py > data/experiments/tier2.log 2>&1 &
    python3 tools/queue_tier2.py --status

Waits for data/experiments/tier1/DONE and the reference net
(tier1/reference/ref.safetensors, parity-checked). REF below is that net; the
baseline of the main groups is B = `mcts:200:REF,mix=0.5` (three seats), and
every arm is one candidate seat. Groups, each one tools/arena_exp.py run
(paired deals, 200 blocks, seed 43, threshold utility>0, logged to the
experiment log, confirmed on fresh deals with --confirm-seed 1047):

  T2-mix         mix=0.25, mix=0 (value-side leaves vs playouts; plan "Retuning")
  T2-c           c=0.25, c=0.5 (I5 c sweep)
  T2-options     the new search options (agent-spec options on mcts specs):
                 qnorm=1 (Q normalisation), gumbel=16 (Gumbel root, m=16),
                 f6=1 (opponent-prior fix), reuse=1 (subtree reuse), and
                 qnorm=1,gumbel=16 (with the two single arms and B: the 2x2;
                 the interaction u(qg) - u(q) - u(g) + 0.25 goes into state.json)
  T2-valueside-mix0.25-EXP  for each Tier-1 experiment whose keeper passed the
                 search check: keeper net vs that experiment's baseline net,
                 both at mix=0.25 (plan "Mix masking": value-side changes are
                 tested at mix 0.5 and 0.25)
  T2-I3          if I3 (width 128, 3 blocks) was kept: the I3 keeper net vs the
                 I3 baseline net at time-calibrated sims, mix 0.5

Time calibration (plan: decide on time-calibrated arenas): per group,
`target/release/calib time --agents BASELINE CAND... --decisions 300` (one
thread) gives each candidate's sims at equal time per decision. If that is
within --time-tol (10%: timing noise on a loaded machine) of the candidate's sims, the arm runs once (LABEL);
otherwise it runs at equal sims (LABEL-eqsims) and at equal time
(LABEL-eqtime), and the decision is the equal-time arm's.

Options the binary does not know: before anything else every candidate spec
is probed with `arena --candidate SPEC --baseline random --players 1`, which
parses the spec and then stops at the player count. An arm whose spec the
binary rejects is skipped; the error text goes to the log, state.json and the
experiment log (decision "skipped: option rejected by the binary").

Resumable: calibrations are cached (GROUP/time-HASH.json), arena_exp resumes
its games, state.json (data/experiments/tier2/state.json) records finished
arms; Ctrl-C stops the running child, which saves; rerun to continue. A rerun
after a rebuild re-probes skipped arms and plays the ones now accepted
(calibrated on their own; finished arms are not touched).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shlex
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import explog  # noqa: E402

PY = os.environ.get("WINGSPAN_PYTHON", str(ROOT.parent / "rs" / "train" / ".venv" / "bin" / "python"))
STOP = {"n": 0}


def say(msg: str) -> None:
    print(f"{time.strftime('%F %T')} {msg}", flush=True)


def spec(sims: int, net, **opts) -> str:
    """mcts:SIMS:NET with options in the given order (mix first)."""
    return f"mcts:{sims}:{net}" + "".join(f",{k}={v}" for k, v in opts.items())


class Q:
    def __init__(self, a):
        self.a = a
        self.out = Path(a.out)
        self.bin = Path(a.bin_dir)
        self.st_path = self.out / "state.json"
        try:
            self.st = json.loads(self.st_path.read_text())
        except (OSError, ValueError):
            self.st = {"done": {}, "skipped": {}, "calib": {}}

    def save(self):
        self.out.mkdir(parents=True, exist_ok=True)
        tmp = self.st_path.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.st, indent=1))
        os.replace(tmp, self.st_path)

    def run(self, cmd: list, stdout=None) -> int | None:
        cmd = [str(c) for c in cmd]
        say("$ " + shlex.join(cmd))
        p = subprocess.Popen(cmd, start_new_session=True, stdout=stdout)
        while p.poll() is None:
            if STOP["n"]:
                p.send_signal(signal.SIGINT)
                p.wait()
                return None
            time.sleep(2)
        return p.returncode

    # ---------------------------------------------------------------- checks

    def accepts(self, group: str, label: str, cand: str) -> bool:
        """Does the arena binary parse this spec? (Probe: --players 1 stops right after parsing.)"""
        key = f"{group}/{label}"
        r = subprocess.run([str(self.bin / "arena"), "--candidate", cand, "--baseline", "random", "--players", "1",
                            "--blocks", "1", "--out", os.devnull], capture_output=True, text=True)
        err = (r.stderr or "").strip()
        if r.returncode == 0 or "--players must be" in err:
            # Parsed (exit 0 would be unexpected, but the spec parsed too).
            if key in self.st["skipped"]:
                say(f"{group}: {label} is accepted by the binary now")
                del self.st["skipped"][key]
                self.save()
            return True
        say(f"{group}: skipping {label}: the binary rejects {cand!r}: {err}")
        old = self.st["skipped"].get(key)
        self.st["skipped"][key] = {"candidate": cand, "error": err, "when": time.strftime("%F %T")}
        self.save()
        if old and old.get("error") == err and old.get("candidate") == cand:
            return False   # already logged
        explog.append({"id": f"{group}-{label}", "tier": "2", "hypothesis": "", "flag": cand, "baseline": "",
                       "metric": "", "result": None, "ci": None, "threshold": "",
                       "decision": "skipped: option rejected by the binary", "note": err,
                       "when": time.strftime("%Y-%m-%d %H:%M:%S"), **explog.provenance()})
        return False

    def calibrate(self, group: str, base: str, cands: dict) -> dict | None:
        """{label: equal-time sims} for candidates whose spec starts mcts:SIMS:."""
        gdir = self.out / group
        gdir.mkdir(parents=True, exist_ok=True)
        agents = [base] + list(cands.values())
        # One calibration file per agent set (a rerun that adds arms calibrates only those).
        tag = hashlib.sha256(json.dumps(agents).encode()).hexdigest()[:8]
        tj = gdir / f"time-{tag}.json"
        if tj.exists():
            d = json.loads(tj.read_text())
            if d.get("args", {}).get("agents") != agents:
                tj.unlink()
        if not tj.exists():
            tmp = gdir / "time.json.tmp"
            with open(gdir / f"time-{tag}.txt", "w") as f:
                rc = self.run([self.bin / "calib", "time", "--agents", *agents, "--decisions", self.a.calib_decisions,
                               "--seed", 7, "--out", tmp], stdout=f)
            if rc is None:
                return None
            if rc != 0 or not tmp.exists():
                say(f"{group}: calib time failed (exit {rc}); see {gdir / f'time-{tag}.txt'}")
                return None
            os.replace(tmp, tj)
        d = json.loads(tj.read_text())
        by = {r["agent"]: r for r in d["agents"]}
        eq = {}
        for label, c in cands.items():
            x = (by.get(c) or {}).get("sims_matching_first_agent")
            eq[label] = None if x is None else max(1, int(round(x)))
        prev = (self.st["calib"].get(group) or {}).get("eq_sims", {})
        self.st["calib"][group] = {"baseline": base, "eq_sims": {**prev, **eq}, "target_ms": d.get("target_ms")}
        self.save()
        return eq

    # ---------------------------------------------------------------- groups

    def group(self, name: str, base: str, arms: list, hyp: str) -> int:
        """arms: [(label, sims, net, opts)]; candidate = spec(sims, net, **opts).
        Arms already finished (state.json done[name].arms) are not replayed; an
        arm the binary rejected before and accepts now is played on a rerun."""
        finished = (self.st["done"].get(name) or {}).get("arms", {})
        cands = {}
        for label, sims, net, opts in arms:
            if label in finished:
                continue
            c = spec(sims, net, **opts)
            if self.accepts(name, label, c):
                cands[label] = (sims, net, opts, c)
        if not cands:
            if not finished:
                say(f"{name}: every arm skipped (the binary rejects them); rerun after a rebuild")
            return 0
        eq = self.calibrate(name, base, {k: v[3] for k, v in cands.items()})
        if eq is None:
            return 130 if STOP["n"] else 1
        arm_args, basis = [], {}
        for label, (sims, net, opts, c) in cands.items():
            e = eq.get(label)
            if e is None or abs(e - sims) <= self.a.time_tol * sims:
                arm_args.append(f"{label}={c}")
                basis[label] = label
            else:
                arm_args += [f"{label}-eqsims={c}", f"{label}-eqtime={spec(e, net, **opts)}"]
                basis[label] = f"{label}-eqtime"
        gdir = self.out / name
        cmd = [PY, ROOT / "tools" / "arena_exp.py", "--name", name, "--baseline", base]
        for x in arm_args:
            cmd += ["--arm", x]
        cmd += ["--blocks", self.a.blocks, "--seed", self.a.seed, "--threads", self.a.threads, "--threshold", "utility>0",
                "--hypothesis", hyp, "--out", gdir / "arena", "--arena", self.bin / "arena"]
        if self.a.confirm_seed:
            cmd += ["--confirm-seed", self.a.confirm_seed]
        rc = self.run(cmd)
        if rc is None:
            return 130
        res = dict(finished)
        for label, b in basis.items():
            try:
                s = json.loads((gdir / "arena" / f"{b}.summary.json").read_text())
            except (OSError, ValueError):
                say(f"{name}: no arena summary for {b} (exit {rc}); rerun to resume")
                return 1
            res[label] = {"decided_on": b, "decision": s.get("decision"), "utility": s.get("utility"),
                          "utility_ci95": s.get("utility_ci95"), "eq_sims": eq.get(label),
                          "candidate": s.get("candidate")}
        self.st["done"][name] = {"baseline": base, "arms": res, "arena_dir": str(gdir / "arena")}
        self.save()
        say(f"{name}: " + ", ".join(f"{k} {v['decision']} (u {v['utility']})" for k, v in res.items()))
        return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--tier1", default=str(ROOT / "data" / "experiments" / "tier1"))
    ap.add_argument("--out", default=str(ROOT / "data" / "experiments" / "tier2"))
    ap.add_argument("--bin-dir", default=str(ROOT / "target" / "release"), help="arena and calib")
    ap.add_argument("--sims", type=int, default=200)
    ap.add_argument("--blocks", type=int, default=200)
    ap.add_argument("--seed", type=int, default=43)
    ap.add_argument("--confirm-seed", type=int, default=1047, help="0: no confirmation run")
    ap.add_argument("--threads", type=int, default=12)
    ap.add_argument("--calib-decisions", type=int, default=300)
    ap.add_argument("--time-tol", type=float, default=0.10)
    ap.add_argument("--status", action="store_true")
    a = ap.parse_args()
    q = Q(a)
    if a.status:
        print(json.dumps(q.st, indent=1))
        return 0
    signal.signal(signal.SIGINT, lambda *_: STOP.__setitem__("n", 1))
    t1 = Path(a.tier1)
    ref = t1 / "reference" / "ref.safetensors"
    while not (t1 / "DONE").exists() or not (t1 / "reference" / "parity.ok").exists():
        if STOP["n"]:
            return 130
        time.sleep(60)
    t1st = json.loads((t1 / "state.json").read_text())
    S = a.sims
    B = spec(S, ref, mix=0.5)
    say(f"tier 2: reference {ref} (Tier-1 stack: {' '.join(t1st.get('stack', [])) or 'none'}), baseline {B}")

    groups = [
        ("T2-mix", B, [("mix0.25", S, ref, {"mix": 0.25}), ("mix0", S, ref, {"mix": 0})],
         "A different leaf mix (more net value, fewer playouts) plays better at equal time"),
        ("T2-c", B, [("c0.25", S, ref, {"mix": 0.5, "c": 0.25}), ("c0.5", S, ref, {"mix": 0.5, "c": 0.5})],
         "I5: a lower PUCT c plays better than c=1"),
        ("T2-options", B, [("qnorm", S, ref, {"mix": 0.5, "qnorm": 1}),
                           ("gumbel16", S, ref, {"mix": 0.5, "gumbel": 16}),
                           ("qnorm+gumbel16", S, ref, {"mix": 0.5, "qnorm": 1, "gumbel": 16}),
                           ("f6", S, ref, {"mix": 0.5, "f6": 1}),
                           ("reuse", S, ref, {"mix": 0.5, "reuse": 1})],
         "The new search option plays better than the plain search (I5 2x2, F6, I7 subtree reuse)"),
    ]
    for name, d in t1st.get("done", {}).items():
        sc = d.get("search") or {}
        if d.get("kept") and sc.get("pass"):
            kn = t1 / name / d["kept"] / "s1" / "net.safetensors"
            bn = t1 / name / "base" / "s1" / "net.safetensors"
            groups.append((f"T2-valueside-mix0.25-{name}", spec(S, bn, mix=0.25), [(d["kept"], S, kn, {"mix": 0.25})],
                           f"The Tier-1 keeper {name}:{d['kept']} still wins with less playout in the leaf (mix 0.25)"))
    i3 = t1st.get("done", {}).get("I3-small-net") or {}
    if i3.get("kept"):
        kn = t1 / "I3-small-net" / i3["kept"] / "s1" / "net.safetensors"
        bn = t1 / "I3-small-net" / "base" / "s1" / "net.safetensors"
        groups.append(("T2-I3", spec(S, bn, mix=0.5), [(i3["kept"], S, kn, {"mix": 0.5})],
                       "I3: the small net plays at least as well at equal time (it is cheaper per eval)"))
    for name, base, arms, hyp in groups:
        rc = q.group(name, base, arms, hyp)
        if rc:
            if rc == 130:
                say("stopped; rerun to resume")
            return rc
    # 2x2 qnorm x gumbel: interaction on the decision basis of each cell (B's cell is 0.25 by symmetry).
    o = (q.st["done"].get("T2-options") or {}).get("arms", {})
    if all(k in o and o[k].get("utility") is not None for k in ("qnorm", "gumbel16", "qnorm+gumbel16")):
        q.st["interaction_qnorm_gumbel"] = {
            "value": round(o["qnorm+gumbel16"]["utility"] - o["qnorm"]["utility"] - o["gumbel16"]["utility"] + 0.25, 4),
            "definition": "u(qnorm+gumbel16) - u(qnorm) - u(gumbel16) + 0.25 (utility vs B; SE about 2x a main effect's)"}
        q.save()
    (q.out / "DONE").write_text("ok\n")
    say("tier 2 done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
