"""CMA-ES over phase's play-AI numbers on Limited games (our version of phase's
`ai_tune`, which tunes on three constructed duel decks).

A candidate is a `cfg=` file for our phase seat (see `room/src/phase_agent.rs`):
  - weight_mult: 9 factors on phase's EvalWeights (early, mid, late alike), exp(0.5 x)
  - profile: risk_tolerance, interaction_patience, stabilize_bias
  - keyword_bonuses: 10 creature keyword numbers
Fitness: 8-seat FDN pods, `phase:DIFF:play=1:hdraft:cfg=CAND*4` against the
untuned `phase:DIFF:play=1:hdraft*4`. Our heuristic drafts and builds for both
(hdraft), so only play differs. All candidates of one generation share the same
deals (seed per generation); the untuned mean is measured alongside every
generation so a lucky deal set can't pass as progress.

Resumable: OUT/state.json after every candidate; stop with SIGTERM/^C or the
job's STOP file and rerun to continue.

usage: python3.12 mtg/tools/tune_phase.py OUT_DIR [--gens 15 --lam 12 --rooms 60 --threads 4]
"""
import argparse
import json
import math
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]

WEIGHTS = ["life", "aggression", "board_presence", "board_power", "board_toughness", "hand_size",
           "zone_quality", "card_advantage", "synergy"]
# (preset value for Hard, scale, lo, hi)
PROFILE = {"risk_tolerance": (0.55, 0.2, 0.05, 2.0), "interaction_patience": (0.9, 0.2, 0.05, 0.98),
           "stabilize_bias": (1.1, 0.3, 0.05, 3.0)}
KEYWORDS = {"flying_mult": (1.0, 0.5), "trample_mult": (0.5, 0.3), "deathtouch_flat": (3.0, 1.0),
            "lifelink_mult": (0.5, 0.3), "hexproof_flat": (2.0, 1.0), "indestructible_flat": (4.0, 1.5),
            "first_strike_mult": (0.8, 0.4), "vigilance_flat": (1.0, 0.5), "menace_mult": (0.5, 0.3),
            "tapped_penalty": (1.5, 0.5)}
NAMES = [f"w.{w}" for w in WEIGHTS] + [f"p.{k}" for k in PROFILE] + [f"k.{k}" for k in KEYWORDS]
N = len(NAMES)


def to_cfg(x):
    """Search space (0 = Hard preset) -> cfg JSON."""
    x = list(x)
    w = {k: round(math.exp(0.5 * x[i]), 4) for i, k in enumerate(WEIGHTS)}
    o = len(WEIGHTS)
    p = {k: round(float(np.clip(b + s * x[o + i], lo, hi)), 4) for i, (k, (b, s, lo, hi)) in enumerate(PROFILE.items())}
    o += len(PROFILE)
    kw = {k: round(max(0.0, b + s * x[o + i]), 4) for i, (k, (b, s)) in enumerate(KEYWORDS.items())}
    return {"weight_mult": w, "profile": p, "keyword_bonuses": kw}


def win_rate(path: Path):
    """Decisive games won by the cfg= seats against the untuned seats."""
    w = l = 0
    for line in open(path):
        d = json.loads(line)
        ag = d["agents"]
        for m in d["matches"]:
            a, b = m["seats"]
            ca, cb = "cfg=" in ag[a], "cfg=" in ag[b]
            if ca == cb:
                continue
            cand = a if ca else b
            for g in m["games"]:
                if g.get("winner") is None:
                    continue
                w += g["winner"] == cand
                l += g["winner"] != cand
    return w / max(1, w + l), w + l


class Stopped(Exception):
    pass


class CMA:
    """Plain (mu/mu_w, lambda)-CMA-ES (Hansen's tutorial), state as JSON lists."""

    def __init__(self, n, lam, sigma, S=None):
        self.n, self.lam = n, lam
        self.mu = lam // 2
        w = np.log(self.mu + 0.5) - np.log(np.arange(1, self.mu + 1))
        self.w = w / w.sum()
        self.mueff = 1 / (self.w ** 2).sum()
        self.cc = (4 + self.mueff / n) / (n + 4 + 2 * self.mueff / n)
        self.cs = (self.mueff + 2) / (n + self.mueff + 5)
        self.c1 = 2 / ((n + 1.3) ** 2 + self.mueff)
        self.cmu = min(1 - self.c1, 2 * (self.mueff - 2 + 1 / self.mueff) / ((n + 2) ** 2 + self.mueff))
        self.damps = 1 + 2 * max(0, math.sqrt((self.mueff - 1) / (n + 1)) - 1) + self.cs
        self.chiN = math.sqrt(n) * (1 - 1 / (4 * n) + 1 / (21 * n * n))
        if S:
            self.m, self.sigma = np.array(S["m"]), S["sigma"]
            self.C, self.pc, self.ps = np.array(S["C"]), np.array(S["pc"]), np.array(S["ps"])
            self.gen = S["gen"]
        else:
            self.m, self.sigma = np.zeros(n), sigma
            self.C, self.pc, self.ps = np.eye(n), np.zeros(n), np.zeros(n)
            self.gen = 0

    def state(self):
        return {"m": self.m.tolist(), "sigma": self.sigma, "C": self.C.tolist(), "pc": self.pc.tolist(),
                "ps": self.ps.tolist(), "gen": self.gen}

    def ask(self, rng):
        vals, B = np.linalg.eigh(self.C)
        D = np.sqrt(np.maximum(vals, 1e-20))
        z = rng.standard_normal((self.lam, self.n))
        return [(self.m + self.sigma * (B @ (D * zi))).tolist() for zi in z]

    def tell(self, xs, fits):
        """fits: higher is better."""
        xs = np.array(xs)
        order = np.argsort(-np.array(fits))
        old = self.m.copy()
        sel = xs[order[:self.mu]]
        self.m = self.w @ sel
        vals, B = np.linalg.eigh(self.C)
        D = np.sqrt(np.maximum(vals, 1e-20))
        invsqrtC = B @ np.diag(1 / D) @ B.T
        y = (self.m - old) / self.sigma
        self.ps = (1 - self.cs) * self.ps + math.sqrt(self.cs * (2 - self.cs) * self.mueff) * invsqrtC @ y
        hsig = np.linalg.norm(self.ps) / math.sqrt(1 - (1 - self.cs) ** (2 * (self.gen + 1))) / self.chiN < 1.4 + 2 / (self.n + 1)
        self.pc = (1 - self.cc) * self.pc + hsig * math.sqrt(self.cc * (2 - self.cc) * self.mueff) * y
        art = (sel - old) / self.sigma
        self.C = ((1 - self.c1 - self.cmu) * self.C + self.c1 * (np.outer(self.pc, self.pc) + (1 - hsig) * self.cc * (2 - self.cc) * self.C)
                  + self.cmu * art.T @ np.diag(self.w) @ art)
        self.C = (self.C + self.C.T) / 2
        self.sigma *= math.exp((self.cs / self.damps) * (np.linalg.norm(self.ps) / self.chiN - 1))
        self.gen += 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--set", default="FDN")
    ap.add_argument("--difficulty", default="hard")
    ap.add_argument("--gens", type=int, default=15)
    ap.add_argument("--lam", type=int, default=12, help="candidates per generation")
    ap.add_argument("--sigma", type=float, default=0.6, help="initial step (search-space units)")
    ap.add_argument("--rooms", type=int, default=60)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--nice", type=int, default=15, help="run at this niceness (leave the Mac usable)")
    ap.add_argument("--bin", default=str(REPO / "mtg/data.nosync/heur-lab/bin/mtg3"))
    ap.add_argument("--job")
    a = ap.parse_args()

    os.nice(a.nice)
    np.seterr(all="ignore")  # macOS Accelerate matmul raises spurious warnings
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    job = Path(a.job) if a.job else None
    state_f = out / "state.json"
    S = json.loads(state_f.read_text()) if state_f.exists() else None
    cma = CMA(N, a.lam, a.sigma, S["cma"] if S else None)
    if not S:
        S = {"names": NAMES, "seed": 9000, "cand": None, "fit": None, "games": None, "history": []}
    rng = np.random.default_rng(4321 + cma.gen)
    base = f"phase:{a.difficulty}:play=1:hdraft"

    def save():
        S["cma"] = cma.state()
        tmp = state_f.with_suffix(".tmp"); tmp.write_text(json.dumps(S)); os.replace(tmp, state_f)

    def status(note):
        if job:
            (job / "status.json").write_text(json.dumps({"run": job.name, "iter": cma.gen, "iters": a.gens,
                                                         "updated": time.strftime("%F %T"), "note": note}))

    def stop_mode():
        if job and (job / "STOP").exists():
            return (job / "STOP").read_text().strip() or "after"
        return None

    proc = {"p": None}

    def on_term(*_):
        if proc["p"]:
            proc["p"].terminate()
        raise Stopped()
    signal.signal(signal.SIGTERM, on_term)
    signal.signal(signal.SIGINT, on_term)
    if job:
        (job / "ppo.pid").write_text(str(os.getpid()))
        (job / "STOP").unlink(missing_ok=True)

    def measure(x, tag, seed):
        cf = out / f"cfg-{tag}.json"
        cf.write_text(json.dumps(to_cfg(x)))
        rf = out / f"rooms-{tag}.jsonl"
        rf.unlink(missing_ok=True)
        cmd = [a.bin, "run", "--format", f"set:{a.set}", "--agents", f"{base}:cfg={cf}*4,{base}*4",
               "--rooms", str(a.rooms), "--seed", str(seed), "--threads", str(a.threads), "--out", str(rf)]
        proc["p"] = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=open(out / "rooms.err", "w"))
        while proc["p"].poll() is None:
            time.sleep(2)
            if stop_mode() == "now":
                proc["p"].terminate(); proc["p"].wait()
                raise Stopped()
        rc = proc["p"].returncode; proc["p"] = None
        if rc != 0:
            raise RuntimeError(f"rooms failed ({rc}): {' '.join(cmd)}; see {out / 'rooms.err'}")
        r = win_rate(rf)
        if r[1] == 0:
            raise RuntimeError(f"no decisive games in {rf} (rooms failing? see {out / 'rooms.err'})")
        rf.unlink(); cf.unlink()
        return r

    try:
        while cma.gen < a.gens:
            g = cma.gen
            seed = S["seed"] + g
            if S["cand"] is None:
                # slot 0 measures the current mean, the rest are CMA samples
                S["cand"] = [cma.m.tolist()] + cma.ask(rng)
                S["fit"] = [None] * len(S["cand"]); S["games"] = [0] * len(S["cand"])
                save()
            for i, x in enumerate(S["cand"]):
                if S["fit"][i] is not None:
                    continue
                if stop_mode():
                    raise Stopped()
                status(f"gen {g}: {'mean' if i == 0 else f'candidate {i}/{a.lam}'}")
                S["fit"][i], S["games"][i] = measure(x, f"g{g:02d}-{i:02d}", seed)
                save()
            fits = S["fit"][1:]
            best = 1 + int(np.argmax(fits))
            se = math.sqrt(0.25 / max(1, S["games"][0]))
            S["history"].append({"gen": g, "seed": seed, "mean_fit": S["fit"][0], "best": S["fit"][best],
                                 "pop_mean": float(np.mean(fits)), "sigma": cma.sigma, "se": round(se, 4),
                                 "games": S["games"][0], "time": time.strftime("%F %T")})
            (out / f"mean-g{g:02d}.json").write_text(json.dumps({"fit": S["fit"][0], "cfg": to_cfg(S["cand"][0])}))
            print(f"gen {g}: mean {S['fit'][0]:.3f} (±{1.96 * se:.3f}, {S['games'][0]} games)  best {S['fit'][best]:.3f}"
                  f"  pop {np.mean(fits):.3f}  sigma {cma.sigma:.3f}", flush=True)
            cma.tell(S["cand"][1:], fits)
            S["cand"] = None
            save()
        (out / "final.json").write_text(json.dumps({"cfg": to_cfg(cma.m), "x": cma.m.tolist(), "names": NAMES}))
        (out / "final-cfg.json").write_text(json.dumps(to_cfg(cma.m)))  # loadable as cfg=
        status("finished")
    except Stopped:
        save()
        status("paused")
    finally:
        if job:
            (job / "ppo.pid").unlink(missing_ok=True)


if __name__ == "__main__":
    main()
