"""Opponent pool with quality sampling, and the exploiter lifecycle
(selfplay/LEAGUE.md E1, E2). Used by ppo.py; no game code.

League file (--league FILE.json), re-read every iteration so frozen
exploiters appended by other runs show up:

    {"entries": [{"name": "4p-a-i780", "spec": "net:PATH"},
                 {"name": "4p-a", "spec": "latest:brass/data.nosync/runs/4p-a"}],
     "own_past": true,          # also the run's own past-pool nets
     "weighting": "pfsp",       # pfsp: (1-p)^2, var: p(1-p), uniform
     "sigma": 10}               # p = sigmoid(main's margin vs it / sigma)

p is the main net's estimated win share against an opponent, from the
opponent seat's margin in the games it played (an EMA, so it tracks the
main net as it improves). Unplayed opponents start at p = 0.5. pfsp favours
opponents the main net doesn't beat; var favours even matches. Stats live
in RUN/league_stats.json (atomic, resumable).

Specs: anything `collect --opp` takes, plus `latest:RUN_DIR[@T][#bias]`: the
newest kept net of that run, copied into RUN/opp/ so pruning there can't
break a resume here.
"""

from __future__ import annotations

import json
import math
import os
import shutil
from pathlib import Path


def atomic_json(path: Path, obj) -> None:
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(json.dumps(obj, indent=1) + "\n")
    os.replace(tmp, path)


def resolve_spec(spec: str, run: Path) -> str:
    """`latest:RUN_DIR[suffix]` -> `net:COPY[suffix]`; other specs unchanged."""
    if not spec.startswith("latest:"):
        return spec
    body = spec[len("latest:"):]
    cut = min([i for i in (body.find("@"), body.find("#")) if i >= 0], default=len(body))
    src, suffix = Path(body[:cut]), body[cut:]
    nets = sorted((src / "nets").glob("i*.safetensors"), key=lambda p: int(p.stem[1:]))
    # Only nets the source run keeps (multiples of 10); a newer one may vanish.
    nets = [p for p in nets if int(p.stem[1:]) % 10 == 0]
    if not nets:
        raise SystemExit(f"{spec}: no kept nets in {src / 'nets'}")
    dst = run / "opp" / f"{src.name}-{nets[-1].name}"
    if not dst.exists():
        dst.parent.mkdir(exist_ok=True)
        tmp = dst.with_name(dst.name + ".tmp")
        shutil.copy2(nets[-1], tmp)
        os.replace(tmp, dst)
    return f"net:{dst}{suffix}"


class League:
    def __init__(self, path: str, run: Path):
        self.path = Path(path)
        self.run = run
        self.stats_path = run / "league_stats.json"
        self.stats = json.loads(self.stats_path.read_text()) if self.stats_path.exists() else {}

    def _cfg(self) -> dict:
        return json.loads(self.path.read_text())

    def candidates(self, own_pool: list[Path]) -> list[tuple[str, str]]:
        cfg = self._cfg()
        out = [(e["name"], e["spec"]) for e in cfg.get("entries", [])]
        if cfg.get("own_past"):
            out += [(f"self-{p.stem}", f"net:{p}") for p in own_pool]
        return out

    def weights(self, cands: list[tuple[str, str]]) -> list[float]:
        how = self._cfg().get("weighting", "pfsp")
        w = []
        for name, _ in cands:
            p = self.stats.get(name, {}).get("p", 0.5)
            w.append({"pfsp": (1 - p) ** 2, "var": p * (1 - p)}.get(how, 1.0) + 1e-3)
        return w

    def pick(self, rng, own_pool: list[Path]) -> tuple[str, str] | None:
        cands = self.candidates(own_pool)
        if not cands:
            return None
        w = self.weights(cands)
        i = int(rng.choice(len(cands), p=[x / sum(w) for x in w]))
        return cands[i][0], resolve_spec(cands[i][1], self.run)

    def update(self, name: str, opp_seat_margin: float, games: int, alpha: float = 0.3) -> None:
        if games <= 0:
            return
        sigma = self._cfg().get("sigma", 10)
        p_now = 1 / (1 + math.exp(opp_seat_margin / sigma))  # main's share vs it
        s = self.stats.setdefault(name, {"p": 0.5, "n": 0, "games": 0})
        s["p"] = p_now if s["n"] == 0 else (1 - alpha) * s["p"] + alpha * p_now
        s["n"] += 1
        s["games"] += games
        s["last_margin"] = round(-opp_seat_margin, 2)
        atomic_json(self.stats_path, self.stats)


def eval_name(it: int, eval_vs: str) -> str:
    """The eval file ppo.py writes for iteration `it` against --eval-vs."""
    return f"i{it:05d}-vs-{eval_vs.replace(':', '_').replace('/', '_')}.json"


class Lifecycle:
    """Exploiter lifecycle (AlphaStar / TStarBot-X): once the eval against
    --eval-vs shows a gain of --freeze-gain VP (lower CI bound) or
    --freeze-after iterations pass since the last reset, the net is frozen
    into RUN/frozen/, appended to the --freeze-to league file, and the
    weights reset from --reset-from (e.g. the main run's live state.pt).
    Each event is a line in RUN/lifecycle.jsonl. State: (gen, reset_it), kept
    in ppo.py's state.pt."""

    def __init__(self, cfg: dict, run: Path, state: dict | None):
        self.cfg, self.run = cfg, run
        self.gen = (state or {}).get("gen", 0)
        self.reset_it = (state or {}).get("reset_it", 0)

    def state(self) -> dict:
        return {"gen": self.gen, "reset_it": self.reset_it}

    def due(self, it: int) -> dict | None:
        """The reason to freeze now, or None."""
        best = None
        for f in sorted((self.run / "eval").glob("i*.json")) if (self.run / "eval").exists() else []:
            j = int(f.name[1:6])
            if j <= self.reset_it or f.name != eval_name(j, self.cfg["eval_vs"]):
                continue
            r = json.loads(f.read_text())
            best = {"eval_iter": j, "margin": r["margin"], "ci": r.get("margin_ci95", 0.0), "win": r.get("win")}
        gain = self.cfg.get("freeze_gain")
        if best and gain is not None and best["margin"] - best["ci"] >= gain:
            return {"why": "gain", **best}
        after = self.cfg.get("freeze_after")
        if after and it - self.reset_it >= after:
            return {"why": "timeout", **(best or {})}
        return None

    def freeze(self, it: int, net: Path, why: dict) -> str:
        """Copy `net` into RUN/frozen/, add it to the league file; returns its name."""
        name = f"{self.run.name}-g{self.gen}"
        dst = self.run / "frozen" / f"{name}-i{it:05d}.safetensors"
        dst.parent.mkdir(exist_ok=True)
        shutil.copy2(net, dst)
        to = self.cfg.get("freeze_to")
        if to:
            p = Path(to)
            lg = json.loads(p.read_text()) if p.exists() else {"entries": [], "weighting": "pfsp", "sigma": 10}
            if not any(e["name"] == name for e in lg["entries"]):
                lg["entries"].append({"name": name, "spec": f"net:{dst.resolve()}", "why": why})
                atomic_json(p, lg)
        with open(self.run / "lifecycle.jsonl", "a") as f:
            f.write(json.dumps({"iter": it, "gen": self.gen, "name": name, "net": str(dst), **why}) + "\n")
        self.gen += 1
        self.reset_it = it
        return name
