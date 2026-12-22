#!/usr/bin/env python3
"""Analyses of a training run for the dashboard (trainctl serve runs this in
the background for the runs a computer owns; it can also be run by hand).

    python3.12 mtg/tools/run_analyze.py RUN_DIR [--once] [--human-every 10] [--games-every 5]

Writes RUN/analysis/ (each file atomically; a pass only does what is missing,
so it is safe to stop at any time and rerun):

- humanpick/iNNNNN.json (draft runs): the net snapshot RUN/nets/iNNNNN.safetensors
  scored on held-out 17Lands drafts (data.nosync/human/<set>-premier/test,
  never trained on): top-1 agreement with the human's pick and NLL, overall,
  per pack and per pick range. The pretrained pick net scored 68.3%.
- games/iNNNNN.json: facts from a sample of the iteration's games
  (RUN/games/iNNNNN.bin.zst), replayed by the `stats` subcommand of the run's
  own program ("program" names it). A log says nothing about the engine it was
  played on, so a game from aky-play (Antikythera) is never given to mtg-play
  (phase), or the other way round: draft colours and per-card pick positions; build lands, curve
  and colours; play turns, play/draw results, how games ended. Aggregated over
  the games and seats the trained net played.

Light by design: CPU only, 2 torch threads, nice 10, a capped sample.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np

MTG = Path(__file__).resolve().parents[1]
REPO = MTG.parent
sys.path.insert(0, str(REPO / "selfplay" / "train"))
sys.path.insert(0, str(REPO / "selfplay" / "tools"))
sys.path.insert(0, str(MTG / "train"))
from trainctl import ENGINES, EXE, layer_of, program  # noqa: E402

HUMAN_ROWS = 120_000  # held-out picks scored per snapshot (of ~961k)
SPREAD = '"sample": "spread"'
GAMES_SAMPLE = 48     # games replayed per analysed iteration
WUBRG = "WUBRG"


def atomic_json(path: Path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(json.dumps(obj))
    os.replace(tmp, path)


def run_env(rd: Path) -> dict:
    """The run's MTG_* environment (env.json, portable paths resolved)."""
    env = dict(os.environ)
    try:
        # Same convention as trainctl's load_env: paths stored as {repo}/...
        env.update({k: v.replace("{repo}", str(REPO)) for k, v in json.loads((rd / "env.json").read_text()).items()})
    except (OSError, ValueError):
        pass
    return env


def set_code(env: dict) -> str | None:
    m = re.match(r"set:([A-Za-z0-9]+)$", env.get("MTG_FORMAT", ""))
    return m.group(1).upper() if m else None


# ---------------------------------------------------------------- human picks

_human_cache: dict = {}


def human_batch(set_: str, spec: dict):
    """The first HUMAN_ROWS held-out picks, loaded once per process."""
    key = set_
    if key in _human_cache:
        return _human_cache[key]
    import pretrain
    d = MTG / "data.nosync" / "human" / f"{set_.lower()}-premier"
    tspec = json.loads((d / "spec.json").read_text())
    same = {k: v for k, v in tspec.items() if k != "entity"} == {k: v for k, v in spec.items() if k != "entity"}
    if not same:
        _human_cache[key] = None
        return None
    b = pretrain.load(d / "test" / "s000", tspec)
    _human_cache[key] = b
    return b


def score_human(rd: Path, net: Path, set_: str) -> dict | None:
    import torch
    import pretrain
    from model import Net
    torch.set_num_threads(2)
    spec = json.loads((rd / "spec.json").read_text())
    b = human_batch(set_, spec)
    if b is None:
        return None
    from safetensors import safe_open
    with safe_open(str(net), "pt") as f:
        meta = f.metadata()
        sd = {k: f.get_tensor(k) for k in f.keys()}
    model = Net(spec, width=int(meta["width"]), blocks=int(meta["blocks"]), residual=meta["residual"] == "1",
                head=int(sd["value1.weight"].shape[0]), ids="ent1.weight" not in sd or "sparse.weight" in sd,
                ent_hidden=int(sd["ent1.weight"].shape[0]) if "ent1.weight" in sd else 256,
                styles=int(sd["style.weight"].shape[0]) if "style.weight" in sd else 0)
    model.load_state_dict(sd, strict=False)
    if spec.get("entity"):
        e = spec["entity"]
        model.set_entities(np.fromfile(rd / "entities.f32", dtype=np.float32).reshape(e["n_rows"], -1))
    model.eval()
    agg: dict[str, list[float]] = {}

    def add(k, hit, nll):
        s = agg.setdefault(k, [0.0, 0.0, 0.0])
        s[0] += float(hit.sum()); s[1] += float(nll.sum()); s[2] += len(hit)

    n = min(len(b["act"]), HUMAN_ROWS)
    with torch.no_grad():
        for i in range(0, n, 4096):
            rows = np.arange(i, min(i + 4096, n))
            lp = pretrain.logits(model, b, rows, torch.device("cpu"))
            act = torch.from_numpy(b["act"][rows].astype(np.int64))
            hit = (lp.argmax(1) == act).numpy()
            nll = (-lp.gather(1, act[:, None])[:, 0]).numpy()
            add("all", hit, nll)
            pack, pick = b["obs"][rows, 0], b["obs"][rows, 1]
            for p in range(3):
                m = pack == p
                add(f"pack{p + 1}", hit[m], nll[m])
            for lo, hi in ((0, 1), (1, 5), (5, 9), (9, 15)):
                m = (pick >= lo) & (pick < hi)
                add(f"pick{lo + 1}-{hi}", hit[m], nll[m])
    return {k: {"top1": round(s[0] / max(s[2], 1), 4), "nll": round(s[1] / max(s[2], 1), 4), "n": int(s[2])}
            for k, s in agg.items()}


# ---------------------------------------------------------------- game stats

def colors_key(s) -> str:
    if isinstance(s, int):
        return "".join(c for k, c in enumerate(WUBRG) if s >> k & 1)
    return "".join(c for c in WUBRG if c in (s or ""))


def replay_stats(binp: Path, log: Path, env: dict, players: int, sample: int, games: int | None) -> list[dict]:
    """The binary's `stats` lines for a sample of the log's games, spread
    over the whole log: a log is written in the order games finish, so its
    first games are the short ones (taking them made games look ~1.5 turns
    per player shorter than they are)."""
    every = max(1, (games or 0) // sample)
    out = subprocess.run([str(binp), "stats", "--log", str(log), "--every", str(every), "--max", str(sample)],
                         capture_output=True, text=True, env=env, timeout=900)
    if out.returncode != 0:
        raise RuntimeError(out.stderr.strip()[-400:] or f"exit {out.returncode}")
    rows = []
    for line in out.stdout.splitlines():
        try:
            rows.append(json.loads(line))
        except ValueError:
            pass
    return rows


def aggregate(layer: str, rows: list[dict], engine: str = "phase") -> dict:
    """One iteration's sampled games -> the dashboard's numbers. The trained
    net's seats are those with policy 0 (the collect convention)."""
    ok = [r for r in rows if "game" in r and isinstance(r["game"], dict)]
    out = {"games": len(ok), "errors": sum(1 for r in rows if "error" in r)}
    if not ok:
        return out
    net_seat = lambda r, s: (r.get("policies") or [0] * 8)[s] == 0 if s < len(r.get("policies") or []) else True
    if layer == "draft":
        colors, picks = Counter(), defaultdict(list)
        scores = []
        for r in ok:
            for s, seat in enumerate(r["game"].get("seats", [])):
                if not net_seat(r, s):
                    continue
                colors[colors_key(seat.get("deck_colors") or seat.get("colors"))] += 1
                for k, name in enumerate(seat.get("picks", [])):
                    no = (seat.get("pick_numbers") or [])[k] if k < len(seat.get("pick_numbers") or []) else k + 1
                    picks[name].append(no)
                if isinstance(seat.get("score"), (int, float)):
                    scores.append(seat["score"])
        n = max(sum(colors.values()), 1)
        out.update({"seats": sum(colors.values()), "colors": {c: round(v / n, 4) for c, v in colors.most_common()},
                    "cards": {nm: {"n": len(v), "ata": round(sum(v) / len(v), 2)} for nm, v in picks.items()},
                    "mean_score": round(sum(scores) / len(scores), 4) if scores else None})
    elif layer == "build":
        lands, curve, colors, n = Counter(), [0.0] * 8, Counter(), 0
        for r in ok:
            g = r["game"]
            n += 1
            if isinstance(g.get("lands"), int):
                lands[min(max(g["lands"], 14), 19)] += 1
            for k, v in enumerate((g.get("curve") or [])[:8]):
                curve[k] += v
            colors[colors_key(g.get("colors"))] += 1
        out.update({"lands": {str(k): round(v / n, 4) for k, v in sorted(lands.items())},
                    "mean_lands": round(sum(k * v for k, v in lands.items()) / max(sum(lands.values()), 1), 3),
                    "curve": [round(c / n, 3) for c in curve],
                    "mean_strength": round(sum(r["game"]["strength"] for r in ok if isinstance(r["game"].get("strength"), (int, float))) / n, 4),
                    "colors": {c: round(v / n, 4) for c, v in colors.most_common()}})
    elif layer == "play":
        turns, ends, mull = [], Counter(), Counter()
        play_w, draw_w, net_w = [0, 0], [0, 0], [0, 0.0]
        for r in ok:
            g = r["game"]
            if isinstance(g.get("turns"), (int, float)):
                turns.append(g["turns"])
            # phase stops a game by the clock, which a replay doesn't repeat: such a game replays as "unfinished".
            # Antikythera counts steps, so there every game must end as it did: "unfinished" stays, as a fault to look at.
            open_ = r.get("unfinished") or g.get("unfinished")
            ends[("time_cap" if engine == "phase" else "unfinished") if open_ else str(g.get("end") or "unknown")] += 1
            for m in g.get("mulligans") or []:
                mull[min(int(m), 3)] += 1
            for s, sc in enumerate(r.get("scores") or []):
                if net_seat(r, s) and isinstance(sc, (int, float)):
                    net_w[0] += 1
                    net_w[1] += (sc + 1) / 2 if -1 <= sc <= 1 else (sc > 0)
            op, w = g.get("first", g.get("on_play")), g.get("winner")
            if isinstance(op, int) and isinstance(w, int):
                for s in (0, 1):
                    rec = play_w if s == op else draw_w
                    rec[0] += 1
                    rec[1] += w == s
        out.update({"mean_turns": round(sum(turns) / len(turns), 3) if turns else None,
                    "turns": dict(sorted(Counter(min(int(t), 30) for t in turns).items())),
                    "win_on_play": round(play_w[1] / play_w[0], 4) if play_w[0] else None,
                    "win_on_draw": round(draw_w[1] / draw_w[0], 4) if draw_w[0] else None,
                    "ends": {k: round(v / len(ok), 4) for k, v in ends.most_common()},
                    "net_win": round(net_w[1] / net_w[0], 4) if net_w[0] else None,
                    "mulligans": {str(k): round(v / max(sum(mull.values()), 1), 4) for k, v in sorted(mull.items())}})
    return out


# ---------------------------------------------------------------- pass

def stats_binary(rd: Path, name: str) -> Path | None:
    """The run's program, for its `stats` subcommand: the build the run has
    pinned if it has that subcommand, else this checkout's release, else iter
    build. Always the program NAME (aky-play or mtg-play), never the other one."""
    for p in (rd / "bin" / (name + EXE), MTG / "target.nosync" / "release" / (name + EXE), MTG / "target.nosync" / "iter" / (name + EXE)):
        if p.exists() and has_stats(p):
            return p
    return None


_has_stats: dict = {}


def has_stats(p: Path) -> bool:
    """Whether a binary was built with the `stats` subcommand (its usage text
    is in the binary), cached by size and mtime."""
    st = p.stat()
    key = (str(p), st.st_size, int(st.st_mtime))
    if key not in _has_stats:
        found, tail = False, b""
        with open(p, "rb") as f:
            while chunk := f.read(1 << 22):
                if b"| stats (see" in tail + chunk:
                    found = True
                    break
                tail = chunk[-16:]
        _has_stats[key] = found
    return _has_stats[key]


def one_pass(rd: Path, human_every: int, games_every: int, budget_s: float) -> dict:
    t0 = time.time()
    cfg = json.loads((rd / "config.json").read_text())
    layer = layer_of(program(cfg))
    done = {"humanpick": 0, "games": 0}
    if not layer:
        return done
    env = run_env(rd)
    set_ = set_code(env)
    an = rd / "analysis"
    # Held-out human picks: every net snapshot (ppo saves one every --past-every).
    if layer == "draft" and set_ and (MTG / "data.nosync" / "human" / f"{set_.lower()}-premier" / "test").exists():
        nets = sorted((rd / "nets").glob("i*.safetensors"))
        for net in reversed(nets):  # newest first
            it = int(net.stem[1:])
            dst = an / "humanpick" / f"{net.stem}.json"
            if dst.exists() or (it % human_every and net != nets[-1] and it != 0):
                continue
            if time.time() - t0 > budget_s:
                break
            try:
                res = score_human(rd, net, set_)
            except Exception as e:  # a broken snapshot is reported, not fatal
                res = {"error": str(e)[:300]}
            if res is None:
                break
            atomic_json(dst, {"iter": it, **res})
            done["humanpick"] += 1
    # Game facts from a sample of the kept games.
    logs = sorted((rd / "games").glob("i*.bin.zst"))
    binp = stats_binary(rd, program(cfg)) if logs else None
    if logs and not binp:
        done["not_analysed"] = f"no {program(cfg)} with a stats command here"
    if binp:
        for log in reversed(logs):
            it = int(log.name[1:6])
            dst = an / "games" / f"i{it:05d}.json"
            if (dst.exists() and SPREAD in dst.read_text()) or (it % games_every and log != logs[-1] and not dst.exists()):
                continue
            if time.time() - t0 > budget_s:
                break
            try:
                res = aggregate(layer, replay_stats(binp, log, env, int(cfg.get("players", 2)), GAMES_SAMPLE, cfg.get("games")), ENGINES[program(cfg)])
            except Exception as e:
                res = {"error": str(e)[:300]}
            res["sample"] = "spread"  # SPREAD: files without it are redone
            atomic_json(dst, {"iter": it, "layer": layer, "program": program(cfg), "pinned": binp.parent == rd / "bin", **res})
            done["games"] += 1
    return done


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run")
    ap.add_argument("--human-every", type=int, default=10)
    ap.add_argument("--games-every", type=int, default=5)
    ap.add_argument("--budget", type=float, default=600, help="seconds per pass")
    ap.add_argument("--loop", type=float, default=0, help="repeat every N seconds (0: one pass)")
    a = ap.parse_args()
    try:
        os.nice(10)
    except (AttributeError, OSError):
        pass
    rd = Path(a.run)
    while True:
        print(json.dumps({"time": time.strftime("%T"), **one_pass(rd, a.human_every, a.games_every, a.budget)}), flush=True)
        if not a.loop:
            break
        time.sleep(a.loop)


if __name__ == "__main__":
    main()
