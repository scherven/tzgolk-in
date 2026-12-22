#!/usr/bin/env python3
"""The bridge run's cycle driver (mtg/BRIDGE_RUN.md, Phase 1), as a trainctl
job on the Mac.

usage: python3.12 mtg/tools/bridge.py CONFIG.json --job RUN_DIR [--set FDN]

The set is --set, else the config's "set", else FDN. The runs it drives, the
folder and the scorer must be of that set, or it stops at once.

Each cycle k, every step resumable (state in DIR/state.json, DIR = the
config's "dir"):

1. pull   newest net of the PC's play run (peer_pull) -> DIR/nets/play-cK.
2. play   that net vs the accepted play net and vs the bot (mtg-play arena on
          the current bridge decks). Accepted if vs-accepted >= 0.5 - CI.
          Plateau (|vs-accepted - 0.5| <= CI) 3 cycles running, or a
          regression 2 cycles running: the PC's play run is stopped (frozen).
3. labels scorer_gen.py DIR/gen/cK: the accepted drafters draft, S_k builds,
          the accepted play net plays (about 8 games per deck).
4. decks  the last two cycles' decks -> RUN_DIR/decks/current.jsonl (the PC's
          play run reads its pulled copy at every collect).
5. refit  scorer_fit.py on the last two cycles -> S_k+1. Kept only if its
          log-loss gain on cycle k's held-out games is no worse than S_k's
          (minus a small margin); then DIR/s-current.json (the draft run's
          MTG_DECK_MODEL) is replaced.
6. draft  the Mac's draft run trains draft_iters more iterations (started and
          stopped through the trainctl API).
7. gate   draft_eval.py: the new draft net vs the accepted one and vs the
          heuristic drafter, games played by the accepted play net. Accepted
          if vs-accepted >= 0.5 - CI and vs-heuristic >= the accepted net's
          vs-heuristic - CI, and the predicted-vs-real gap <= 0.05. Gap > 0.1
          or two rejections running: the draft run is frozen.

Sequential mode (config "sequential": true; 2026-12-19, the run moved to
the PC, so nothing overlaps). Every run is on this computer
("draft_machine" and "peer" both name it). Each cycle starts with a step
"train": the play run is started, trained "play_iters" more iterations, and
stopped, and only then do pull (a local copy of its newest net), play,
labels, decks, refit, draft and gate run, one at a time.

Every decision and its numbers: DIR/cycles.jsonl and RUN_DIR/log.jsonl.
After "end" no new cycle starts; the runs are stopped and a final row
written. RUN_DIR/STOP: "now" stops at once (the step is redone on resume),
anything else after the current step.
"""
from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import random
import shutil
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""
sys.path.insert(0, str(REPO / "selfplay/train"))
sys.path.insert(0, str(REPO / "selfplay/tools"))
sys.path.insert(0, str(REPO / "mtg/tools"))
from model import replace_file  # noqa: E402
import peer_pull  # noqa: E402
import set_files  # noqa: E402
from trainctl import run_format  # noqa: E402

CFG = json.loads((Path.home() / ".trainctl.json").read_text())


def R(p: str) -> str:
    return str(p).replace("{repo}", str(REPO))


def here_path(p: str) -> str:
    """A path written on the other computer, on this one: the part after the
    repo's folder name, under this REPO. Unchanged if it already exists here."""
    if not p or Path(p).exists():
        return p
    norm = str(p).replace("\\", "/")
    marker = "/" + REPO.name + "/"
    if marker in norm:
        return str(REPO / norm.split(marker, 1)[1])
    return p


# ---------------------------------------------------------------- plumbing

class Stop(Exception):
    pass


class Bridge:
    def __init__(self, cfg: dict, job: Path):
        self.c = cfg
        self.job = job
        self.set = set_files.fmt(cfg.get("set", "FDN"))
        self.dir = Path(R(cfg["dir"]))
        self.dir.mkdir(parents=True, exist_ok=True)
        self.sf = self.dir / "state.json"
        self.st = json.loads(self.sf.read_text()) if self.sf.exists() else {
            "format": self.set, "cycle": 0, "done": [], "S": R(cfg["s0"]), "play": R(cfg["play0"]), "draft": R(cfg["draft0"]),
            "draft_vs_heur": None, "play_plateau": 0, "play_regress": 0, "draft_reject": 0,
            "play_frozen": False, "draft_frozen": False, "t0": time.time()}
        # State copied from the other computer names its paths: map them here.
        for key in ("S", "play", "draft"):
            here = here_path(self.st[key])
            if here != self.st[key]:
                self.st[key] = here
        self.threads = str(cfg.get("threads", os.cpu_count()))
        # Another set's scorer or runs would train without any error.
        if self.st.setdefault("format", "set:FDN") != self.set:  # states before 2026-12-21 don't say: FDN's
            sys.exit(f"{self.dir} holds a bridge run on {self.st['format']}, not {self.set}")
        set_files.check_model(self.st["S"], self.set)
        for run in (cfg["play_run"], cfg["draft_run"]):
            rd = Path(R(cfg["runs"])) / run
            if (rd / "env.json").exists() and set_files.fmt(run_format(rd)) != self.set:
                sys.exit(f"{run} is a run on {run_format(rd)}, not {self.set}")
        cur = self.dir / "s-current.json"
        if not cur.exists():
            shutil.copy(self.st["S"], cur)

    # state
    def save(self):
        tmp = self.sf.with_suffix(".tmp"); tmp.write_text(json.dumps(self.st, indent=1)); replace_file(tmp, self.sf)

    def stop_state(self):
        f = self.job / "STOP"
        return ("now" if "now" in f.read_text() else "after") if f.exists() else None

    def status(self, note: str):
        k = self.st["cycle"]
        st = {"run": self.job.name, "iter": k, "iters": None, "elapsed_s": time.time() - self.st["t0"],
              "updated": time.strftime("%F %T"), "note": f"cycle {k}: {note}"}
        tmp = self.job / "status.json.tmp"; tmp.write_text(json.dumps(st)); replace_file(tmp, self.job / "status.json")
        print(time.strftime("%H:%M"), st["note"], flush=True)

    def record(self, row: dict):
        row = {"cycle": self.st["cycle"], "t": time.strftime("%F %T"), **row}
        for f in (self.dir / "cycles.jsonl", self.job / "decisions.jsonl"):
            with open(f, "a") as o:
                o.write(json.dumps(row) + "\n")

    def run(self, cmd: list, env: dict | None = None, capture: bool = False, log: Path | None = None) -> str | None:
        """A child process; killed at STOP "now" (then Stop is raised)."""
        out = open(log, "a") if log else subprocess.DEVNULL
        with subprocess.Popen([str(x) for x in cmd], env=env or os.environ.copy(), cwd=REPO,
                              stdout=subprocess.PIPE if capture else out, stderr=subprocess.PIPE if capture else out,
                              text=True) as p:
            if capture:
                o, e = p.communicate()
            else:
                while p.poll() is None:
                    if self.stop_state() == "now":
                        p.kill(); p.wait()
                        raise Stop
                    time.sleep(2)
                o, e = None, None
        if p.returncode:
            raise RuntimeError(f"{cmd[1] if len(cmd) > 1 else cmd[0]} exited {p.returncode}: {(e or '')[-800:]}")
        return o

    def api(self, act: str, machine: str, run: str, **kw):
        req = urllib.request.Request(f"http://localhost:{CFG.get('port', 8765)}/api/{act}",
                                     data=json.dumps({"machine": machine, "run": run, **kw}).encode(), method="POST",
                                     headers={"X-Token": CFG["token"], "Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=120) as r:
            return json.loads(r.read())

    def run_status(self, machine: str, run: str) -> dict:
        req = urllib.request.Request(f"http://localhost:{CFG.get('port', 8765)}/api/cluster", headers={"X-Token": CFG["token"]})
        with urllib.request.urlopen(req, timeout=120) as r:
            for m in json.loads(r.read()):
                if m.get("name") == machine:
                    for x in m.get("runs", []):
                        if x["run"] == run and x["owner"] == machine:
                            return x
        return {}

    # ------------------------------------------------------------ steps

    def env(self, **kw) -> dict:
        return set_files.env(self.set, **{"MTG_DECK_MODEL": self.dir / "s-current.json", **kw})

    def decks_file(self) -> Path:
        f = self.job / "decks/current.jsonl"
        return f if f.exists() else Path(R(self.c["decks0"]))

    def arena(self, a: str, b: str, deals: int, seed: int) -> dict:
        env = self.env(MTG_HUMAN_DECKS=self.decks_file()); env.pop("MTG_HUMAN_POOLS", None)
        out = self.run([REPO / f"mtg/target.nosync/release/mtg-play{EXE}", "arena", "--a", a, "--b", b, "--deals", deals,
                        "--players", "2", "--threads", self.threads, "--seed", seed, "--quiet"], env, capture=True)
        return json.loads(out)

    def wait_iters(self, machine: str, run: str, n: int, key: str, k: int, what: str):
        """Train `run` on `machine` until n more iterations than when this
        step first started (resumable), then stop it and wait until it has."""
        st = self.run_status(machine, run)
        goal = self.st.setdefault(key, {}).get(str(k))
        if goal is None:
            goal = (st.get("iter") or 0) + n
            self.st[key][str(k)] = goal; self.save()
        if not st.get("running"):
            self.api("start", machine, run)
        while True:
            st = self.run_status(machine, run)
            if (st.get("iter") or 0) >= goal:
                break
            if self.stop_state():
                self.api("stop", machine, run)
                raise Stop
            self.status(f"{what} {st.get('iter')}/{goal}")
            time.sleep(60)
        self.api("stop", machine, run)
        while self.run_status(machine, run).get("running"):
            time.sleep(10)

    def step_train(self, k: int):
        if self.st["play_frozen"]:
            return self.record({"step": "train", "skipped": "play frozen"})
        self.wait_iters(self.c["peer"], self.c["play_run"], self.c["play_iters"], "play_goal", k, "play")
        self.record({"step": "train", "play_iter": self.run_status(self.c["peer"], self.c["play_run"]).get("iter")})

    def step_pull(self, k: int):
        dest = self.dir / f"nets/play-c{k:02d}.safetensors"
        if self.st["play_frozen"]:
            return self.record({"step": "pull", "skipped": "play frozen"})
        if self.c.get("sequential"):
            nets = sorted((Path(R(self.c["runs"])) / self.c["play_run"] / "nets").glob("i*.safetensors"))
            shutil.copy(nets[-1], dest)
            return self.record({"step": "pull", "net": f"nets/{nets[-1].name}"})
        try:
            peer_pull.pull(self.c["peer"], self.c["play_run"], "nets/*.safetensors", dest)
            self.record({"step": "pull", "net": json.loads(dest.with_name(dest.name + ".src").read_text())["path"]})
        except Exception as e:
            self.record({"step": "pull", "error": str(e)[:300]})

    def step_play(self, k: int):
        cand = self.dir / f"nets/play-c{k:02d}.safetensors"
        if self.st["play_frozen"] or not cand.exists():
            return
        deals = self.c["ladder_deals"]
        vs_acc = self.arena(f"net:{cand}", f"net:{self.st['play']}", deals, 7000 + k)
        vs_bot = self.arena(f"net:{cand}", "bot:heuristic", deals, 7100 + k)
        w, ci = vs_acc["win"], vs_acc["win_ci95"]
        accept = w >= 0.5 - ci
        self.st["play_plateau"] = self.st["play_plateau"] + 1 if abs(w - 0.5) <= ci else 0
        self.st["play_regress"] = 0 if accept else self.st["play_regress"] + 1
        row = {"step": "play", "candidate": cand.name, "vs_accepted": w, "ci": ci, "vs_bot": vs_bot["win"],
               "vs_bot_ci": vs_bot["win_ci95"], "accepted": accept, "plateau": self.st["play_plateau"]}
        if accept:
            keep = self.dir / f"nets/play-accepted-c{k:02d}.safetensors"
            shutil.copy(cand, keep)
            self.st["play"] = str(keep)
        if self.st["play_plateau"] >= 3 or self.st["play_regress"] >= 2:
            row["frozen"] = "plateau" if self.st["play_plateau"] >= 3 else "regressed twice"
            self.st["play_frozen"] = True
            try:
                self.api("stop", self.c["peer"], self.c["play_run"])
            except Exception as e:
                row["stop_error"] = str(e)[:200]
        self.record(row)

    def drafters(self) -> str:
        D, P = f"net:{self.st['draft']}", f"net:{R(self.c['draft0'])}"
        return ",".join([f"{D}|{P}@1", f"{D}@1|{D}", f"bot:heuristic|{D}", f"{P}|{D}@1"])

    def step_labels(self, k: int):
        out = self.dir / f"gen/c{k:02d}"
        sj = self.job / f"steps/labels-c{k:02d}"; sj.mkdir(parents=True, exist_ok=True)
        self.run([sys.executable, REPO / "mtg/tools/scorer_gen.py", out, self.st["play"], "--set", self.set, "--drafters", self.drafters(),
                  "--batches", self.c["label_batches"], "--seed-base", 100000 * (k + 1), "--threads", self.threads,
                  "--deals", self.c.get("label_deals", 50), "--games-per-deck", self.c.get("games_per_deck", 8),
                  "--job", sj], self.env(), log=sj / "out.log")
        if self.stop_state():
            raise Stop

    def gen_dirs(self, k: int) -> list:
        ds = [self.dir / f"gen/c{j:02d}" for j in range(max(0, k - 1), k + 1)]
        return [str(d) for d in ds if d.exists()] + ([R(x) for x in self.c.get("gen_seed", [])] if k == 0 else [])

    def step_decks(self, k: int):
        rows = []
        for j in range(max(0, k - 1), k + 1):  # bridge cycles only, never the seed data
            for d in sorted((self.dir / f"gen/c{j:02d}").glob("b*/done")):
                rows += (d.parent / "decks.jsonl").read_text().splitlines()
        f = self.job / "decks/current.jsonl"; f.parent.mkdir(exist_ok=True)
        tmp = f.with_suffix(".tmp"); tmp.write_text("\n".join(rows) + "\n"); replace_file(tmp, f)
        self.record({"step": "decks", "decks": len(rows)})

    def step_refit(self, k: int):
        import scorer_fit as sf
        new = self.dir / f"s-c{k + 1:02d}.json"
        self.run([sys.executable, REPO / "mtg/tools/scorer_fit.py", *self.gen_dirs(k), "--set", self.set, "--out", new,
                  "--report", new.with_suffix(".report.json"), "--C", self.c.get("fit_C", 0.1),
                  "--holdout-every", self.c.get("holdout_every", 4)], capture=True)
        # Both scorers on cycle k's held-out batches (never fitted by either).
        cards = set_files.cards(self.set)
        pools, G = sf.load([str(self.dir / f"gen/c{k:02d}")])  # rows (a, b, win_a, batch), draws dropped
        he = self.c.get("holdout_every", 4)
        G = G[G[:, 3] % he == he - 1]
        X, names, groups = sf.features(pools, cards)
        res = {}
        for name, path in (("old", self.st["S"]), ("new", new)):
            m = json.loads(Path(path).read_text())
            s = sf.human_s(X, names, groups, m)
            d = s[G[:, 0]] - s[G[:, 1]]; y = G[:, 2].astype(float)
            b = float(m["model"].get("intercept", 0.0) or 0.0)
            p = np.clip(1 / (1 + np.exp(-(d + b))), 1e-6, 1 - 1e-6)
            ll = float(-(y * np.log(p) + (1 - y) * np.log(1 - p)).mean())
            slope = float(np.polyfit(d, y - 0.5, 1)[0] * 4) if len(d) > 10 else None  # ~1 when calibrated near 0.5
            res[name] = {"gain_vs_coin": round(np.log(2) - ll, 5), "slope": slope and round(slope, 3), "games": int(len(y))}
        ok = bool(float(res["new"]["gain_vs_coin"]) >= float(res["old"]["gain_vs_coin"]) - self.c.get("fit_margin", 0.002))
        if ok:
            self.st["S"] = str(new)
            tmp = self.dir / "s-current.tmp"; shutil.copy(new, tmp); replace_file(tmp, self.dir / "s-current.json")
        self.record({"step": "refit", "scorer": new.name, "heldout": res, "accepted": ok})

    def step_draft(self, k: int):
        if self.st["draft_frozen"]:
            return self.record({"step": "draft", "skipped": "draft frozen"})
        run = self.c["draft_run"]
        if not self.c["draft_iters"]:  # dry run: take the run's newest net, leave the run alone
            return self.take_draft_net(k, run)
        self.wait_iters(self.c.get("draft_machine", "mac"), run, self.c["draft_iters"], "draft_goal", k, "draft")
        self.take_draft_net(k, run)

    def take_draft_net(self, k: int, run: str):
        nets = sorted((Path(R(self.c["runs"])) / run / "nets").glob("i*.safetensors"))
        cand = self.dir / f"nets/draft-c{k:02d}.safetensors"
        shutil.copy(nets[-1], cand)
        self.record({"step": "draft", "net": nets[-1].name})

    def draft_eval(self, out: Path, arm: str, base: str, **env) -> dict:
        if not (out / "result.json").exists():
            self.run([sys.executable, REPO / "mtg/tools/draft_eval.py", out, arm, self.st["play"], "--set", self.set, "--base", base,
                      "--play-deals", self.c["gate_play_deals"], "--threads", self.threads], self.env(**env), log=out.parent / f"{out.name}.log")
        return json.loads((out / "result.json").read_text())

    def step_gate(self, k: int):
        cand = self.dir / f"nets/draft-c{k:02d}.safetensors"
        if self.st["draft_frozen"] or not cand.exists():
            return
        g = self.dir / f"gates/c{k:02d}"; g.mkdir(parents=True, exist_ok=True)
        if self.st["draft_vs_heur"] is None:  # the accepted drafter's own number, once
            self.st["draft_vs_heur"] = self.draft_eval(g / "accepted-vs-heur", f"net:{self.st['draft']}", "bot:heuristic")["arm_win"]
            self.save()
        va = self.draft_eval(g / "vs-accepted", f"net:{cand}", f"net:{self.st['draft']}")
        vh = self.draft_eval(g / "vs-heur", f"net:{cand}", "bot:heuristic")
        # Predicted: the deck model's margin of the arm's pools (score units ~ win prob vs the field).
        gap = round((0.5 + vh["predicted_margin"]) - vh["arm_win"], 4)
        ok = bool(va["arm_win"] >= 0.5 - va["ci95"] and vh["arm_win"] >= self.st["draft_vs_heur"] - vh["ci95"]
              and gap <= self.c.get("gap_max", 0.05))
        row = {"step": "gate", "vs_accepted": va["arm_win"], "vs_heur": vh["arm_win"], "ci": va["ci95"],
               "accepted_vs_heur": self.st["draft_vs_heur"], "predicted_gap": gap, "accepted": ok}
        if ok:
            self.st["draft"] = str(cand); self.st["draft_vs_heur"] = vh["arm_win"]; self.st["draft_reject"] = 0
        else:
            self.st["draft_reject"] += 1
        if gap > self.c.get("gap_freeze", 0.10) or self.st["draft_reject"] >= 2:
            self.st["draft_frozen"] = True
            row["frozen"] = "predicted-vs-real gap" if gap > self.c.get("gap_freeze", 0.10) else "rejected twice"
        # Measurement only (weekend plan): search over the accepted drafter,
        # no pool leak (MTG_SEARCH_OPP=profile), scored by the current S.
        if self.c.get("search_arm", True):
            ss = self.draft_eval(g / "search-vs-heur", f"search:{self.st['draft']}@{self.c.get('search_opts', 'sims=8,k=4,end=1,same=1,norm=0.02')}",
                                 "bot:heuristic", MTG_SEARCH_OPP="profile")
            row.update({"search_vs_heur": ss["arm_win"], "search_predicted_gap": round(0.5 + ss["predicted_margin"] - ss["arm_win"], 4)})
        self.record(row)

    # ------------------------------------------------------------ loop

    STEPS = ["pull", "play", "labels", "decks", "refit", "draft", "gate"]

    @property
    def steps(self) -> list:
        return (["train"] if self.c.get("sequential") else []) + self.STEPS

    def loop(self):
        end = dt.datetime.fromisoformat(self.c["end"]).timestamp()
        while True:
            k = self.st["cycle"]
            if not self.st["done"] and time.time() > end:
                break
            if self.st["play_frozen"] and self.st["draft_frozen"]:
                self.record({"step": "end", "why": "both layers frozen"})
                break
            for s in self.steps:
                if s in self.st["done"]:
                    continue
                if self.stop_state():
                    raise Stop
                self.status(s)
                t = time.time()
                getattr(self, f"step_{s}")(k)
                self.st["done"].append(s)
                self.st.setdefault("secs", {})[f"c{k}-{s}"] = round(time.time() - t)
                self.save()
            with open(self.job / "log.jsonl", "a") as f:
                f.write(json.dumps({"iter": k + 1, "collect_s": sum(v for x, v in self.st["secs"].items() if x.startswith(f"c{k}-")),
                                    "update_s": 0}) + "\n")
            self.st["cycle"] = k + 1; self.st["done"] = []; self.save()
        for m, r in ((self.c.get("draft_machine", "mac"), self.c["draft_run"]), (self.c["peer"], self.c["play_run"])):
            try:
                self.api("stop", m, r)
            except Exception:
                pass
        self.record({"step": "end", "play": self.st["play"], "draft": self.st["draft"], "S": self.st["S"]})
        self.status("finished")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("config")
    ap.add_argument("--job", required=True)
    ap.add_argument("--set", default=None, help="set code, or a format as MTG_FORMAT writes it (default: the config's \"set\", else FDN)")
    a = ap.parse_args()
    job = Path(a.job)
    (job / "ppo.pid").write_text(str(os.getpid()))
    cfg = json.loads(Path(a.config).read_text())
    if a.set:
        cfg["set"] = a.set
    b = Bridge(cfg, job)
    try:
        b.loop()
    except Stop:
        b.status("paused")
    except KeyboardInterrupt:
        b.status("paused")


if __name__ == "__main__":
    main()
