#!/usr/bin/env python3
"""How fast would MTG training run on this computer? (macOS, Linux, Windows)

    python3 mtg/tools/bench.py [--format set:FDN] [--quick] [--threads N]

Measures, with the default training net (width 256, 6 blocks) at random
weights:
- self-play collection per layer (draft: 8 players, build: 1, play: 2):
  games/s and decisions/s at 1 thread and at all threads;
- the training update: records/s for forward+backward on every torch device
  here (cpu, and mps or cuda when present);
then estimates a PPO iteration (--iter-games games per layer) and iterations
per hour. Writes mtg/data.nosync/bench/<host>.json; compare machines with
`bench.py --compare`.

--real instead runs actual ppo.py iterations per layer (1000 games each by
default, the training net shape, release binaries) in scratch runs and writes
<host>-real.json: the numbers a training run would see. It plays 2 iterations
per layer and times each update on 20 minibatches, scaled up (update time is
proportional to the minibatches trained); --full plays 3 with a warm-up and
whole updates (about 3x longer, same numbers within noise).

play is timed on phase (mtg-play). For the same on Antikythera (aky-play) ask for
it: `--real --layers play-aky`. It gets a column of its own, never play's.

Needs the layer binaries (target.nosync/iter or release: mtg-draft, mtg-build,
mtg-play), python with torch and numpy, and the format's card data. Uses
MTG_HUMAN_DECKS / MTG_HUMAN_POOLS / MTG_DECK_MODEL when set (or found in
data.nosync/human).
"""
from __future__ import annotations

import argparse
import json
import os
import platform
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
import torch

MTG = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(MTG.parent / "selfplay" / "train"))
sys.path.insert(0, str(MTG / "train"))
from model import Net, entity_table, export  # noqa: E402

EXE = ".exe" if os.name == "nt" else ""
LAYERS = [("draft", 8), ("build", 1), ("play", 2)]
PROGRAMS = {"play-aky": "aky-play"}  # the other layers: mtg-LAYER


def ram_gb() -> float:
    try:
        if sys.platform == "darwin":
            return int(subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True).stdout) / 2**30
        if sys.platform.startswith("linux"):
            for line in open("/proc/meminfo"):
                if line.startswith("MemTotal"):
                    return int(line.split()[1]) / 2**20
        if os.name == "nt":
            import ctypes

            class MS(ctypes.Structure):
                _fields_ = [("l", ctypes.c_ulong), ("load", ctypes.c_ulong), ("total", ctypes.c_ulonglong),
                            ("avail", ctypes.c_ulonglong), ("tp", ctypes.c_ulonglong), ("ap", ctypes.c_ulonglong),
                            ("tv", ctypes.c_ulonglong), ("av", ctypes.c_ulonglong), ("ae", ctypes.c_ulonglong)]
            m = MS()
            m.l = ctypes.sizeof(MS)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
            return m.total / 2**30
    except Exception:
        pass
    return 0.0


def machine() -> dict:
    devs = ["cpu"]
    gpu = ""
    if torch.cuda.is_available():
        devs.append("cuda")
        gpu = torch.cuda.get_device_name(0)
    if getattr(torch.backends, "mps", None) and torch.backends.mps.is_available():
        devs.append("mps")
        gpu = gpu or "Apple GPU (MPS)"
    return {"host": socket.gethostname(), "os": f"{platform.system()} {platform.release()}", "arch": platform.machine(),
            "cpu": platform.processor() or platform.machine(), "threads": os.cpu_count(), "ram_gb": round(ram_gb(), 1),
            "python": platform.python_version(), "torch": torch.__version__, "gpu": gpu, "devices": devs}


def find_bin(name: str, prefer: str | None = None) -> Path:
    """The newer of the release and iter builds (training uses release), or
    the PREFER profile's build."""
    if prefer:
        p = MTG / "target.nosync" / prefer / (name + EXE)
        if not p.exists():
            raise SystemExit(f"no {p}: cargo build --profile {prefer} --bin {name}")
        return p
    found = [p for prof in ("release", "iter") if (p := MTG / "target.nosync" / prof / (name + EXE)).exists()]
    if found:
        return max(found, key=lambda p: p.stat().st_mtime)
    raise SystemExit(f"no {name}{EXE} in target.nosync/release or iter: build it first "
                     f"(cargo build --profile iter --bin {name})")


def collect(bin_: Path, net: Path, games: int, players: int, threads: int, out: Path, env: dict) -> dict:
    shutil.rmtree(out, ignore_errors=True)
    t = time.perf_counter()
    subprocess.run([str(bin_), "collect", "--net", str(net), "--games", str(games), "--players", str(players),
                    "--out", str(out), "--threads", str(threads)], check=True, env=env,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    dt = time.perf_counter() - t
    recs = sum(len(np.fromfile(p, dtype=np.uint16)) for p in out.rglob("act.u16"))
    return {"threads": threads, "games": games, "seconds": round(dt, 2), "games_per_s": round(games / dt, 2),
            "decisions_per_s": round(recs / dt, 1), "decisions_per_game": round(recs / max(games, 1), 1)}


def train_speed(spec: dict, table, shard_dir: Path, dev: str, steps: int) -> float:
    import pretrain
    shard = sorted(shard_dir.rglob("act.u16"))[0].parent
    b = pretrain.load(shard, spec)
    n = len(b["act"])
    m = Net(spec, residual=True).to(dev)
    if table is not None:
        m.set_entities(table)
    opt = torch.optim.Adam(m.parameters(), lr=1e-4)
    mb = min(1024, n)
    rng = np.random.default_rng(0)
    done, t = 0, None
    for i in range(steps + 2):
        if i == 2:  # warm-up excluded
            if dev == "cuda":
                torch.cuda.synchronize()
            t, done = time.perf_counter(), 0
        rows = np.sort(rng.choice(n, mb, replace=n < mb))
        lp = pretrain.logits(m, b, rows, dev)
        loss = -lp.max(1).values.mean()
        opt.zero_grad()
        loss.backward()
        opt.step()
        done += mb
    if dev == "cuda":
        torch.cuda.synchronize()
    if dev == "mps":
        torch.mps.synchronize()
    return done / (time.perf_counter() - t)


def real(a, env: dict) -> dict:
    """Actual PPO iterations per layer (ppo.py, the training defaults or the
    given shape), in scratch runs: the per-iteration collect and update time
    a training run would see here. The first iteration is warm-up."""
    out = {}
    py = sys.executable
    for layer, players in LAYERS + [("play-aky", 2)]:
        if layer not in (a.layers or [l for l, _ in LAYERS]):
            continue
        b = find_bin(PROGRAMS.get(layer, f"mtg-{layer}"), prefer=a.profile)
        rd = Path(tempfile.mkdtemp(prefix=f"mtg-bench-{layer}-"))
        cmd = [py, str(MTG.parent / "selfplay" / "train" / "ppo.py"), "--bin", str(b), "--run", str(rd),
               "--players", str(players), "--games", str(a.games), "--iters", str(a.iters),
               "--threads", str(a.threads), "--device", a.device, "--eval-every", "100000",
               "--width", str(a.width), "--blocks", str(a.blocks)]
        if a.residual:
            cmd.append("--residual")
        t = time.time()
        r = subprocess.run(cmd, env={**env, "PPO_BENCH_MINIBATCHES": str(0 if a.full else a.update_minibatches)},
                           capture_output=True, text=True)
        rows = [json.loads(x) for x in (rd / "log.jsonl").read_text().splitlines()] if (rd / "log.jsonl").exists() else []
        shutil.rmtree(rd, ignore_errors=True)
        if r.returncode != 0 or not rows:
            print(f"{layer}: ppo failed\n{r.stdout[-1500:]}{r.stderr[-1500:]}", flush=True)
            continue
        # The first iteration is no slower than later ones (measured), so
        # every iteration counts unless --full asks for a warm-up.
        warm = (rows[1:] or rows) if a.full else rows
        avg = lambda k: sum(x[k] for x in warm) / len(warm)
        it = avg("collect_s") + avg("update_s")
        out[layer] = {"binary": str(b), "games": a.games, "iters": len(rows), "collect_s": round(avg("collect_s"), 1),
                      "update_s": round(avg("update_s"), 1), "games_per_s": round(avg("games_per_s"), 1),
                      "decisions_per_game": round(avg("dec_per_game"), 1), "iters_per_hour": round(3600 / it, 1),
                      "wall_s": round(time.time() - t)}
        e = out[layer]
        print(f"{layer:6} {a.games} games/iteration: collect {e['collect_s']}s, update {e['update_s']}s "
              f"({e['games_per_s']} games/s, {e['decisions_per_game']} decisions/game) -> {e['iters_per_hour']} iterations/hour", flush=True)
    return out


def compare(files: list[Path]):
    rows = [json.loads(f.read_text()) for f in files]
    print(f"{'host':20} {'threads':>7} {'play g/s':>9} {'draft g/s':>9} {'train rec/s':>12} {'play it/h':>9}")
    for r in rows:
        best = max(r["train"].values()) if r["train"] else 0
        print(f"{r['machine']['host'][:20]:20} {r['machine']['threads']:>7} "
              f"{r['collect']['play']['all']['games_per_s']:>9} {r['collect']['draft']['all']['games_per_s']:>9} "
              f"{best:>12.0f} {r['estimate']['play']['iters_per_hour']:>9}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--format", default="set:FDN")
    ap.add_argument("--quick", action="store_true", help="fewer games and steps (about a minute)")
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--iter-games", type=int, default=400, help="games per PPO iteration, for the estimate")
    ap.add_argument("--epochs", type=int, default=4, help="PPO epochs per iteration, for the estimate")
    ap.add_argument("--compare", nargs="*", type=Path, help="print a table of earlier results and exit")
    g = ap.add_argument_group("--real: actual ppo.py iterations per layer")
    g.add_argument("--real", action="store_true", help="time real training iterations instead of the quick measurements")
    g.add_argument("--games", type=int, default=1000, help="games per iteration (ppo.py default)")
    g.add_argument("--iters", type=int, default=None, help="iterations per layer (default 2; --full: 3, the first warm-up)")
    g.add_argument("--update-minibatches", type=int, default=20,
                   help="time the update on this many minibatches and scale up to the full update (0: the whole update)")
    g.add_argument("--full", action="store_true", help="the slow way: 3 iterations with a warm-up, whole updates")
    g.add_argument("--device", default=None, help="training device (default: cuda, else mps, else cpu)")
    g.add_argument("--width", type=int, default=256)
    g.add_argument("--blocks", type=int, default=6)
    g.add_argument("--residual", action="store_true")
    g.add_argument("--layers", nargs="*", choices=[*(l for l, _ in LAYERS), *PROGRAMS], help="only these (default: draft build play)")
    g.add_argument("--profile", default="release", help="cargo profile of the binaries (training uses release)")
    a = ap.parse_args()
    if a.layers and not a.real:
        ap.error("--layers goes with --real")
    if a.compare is not None:
        compare(a.compare or sorted((MTG / "data.nosync" / "bench").glob("*.json")))
        return

    os.environ["MTG_FORMAT"] = a.format
    env = os.environ
    human = MTG / "data.nosync" / "human"
    code = a.format.split(":")[-1].lower()
    for k, f in (("MTG_HUMAN_DECKS", f"{code}-decks.jsonl"), ("MTG_HUMAN_POOLS", f"{code}-pools.jsonl"),
                 ("MTG_DECK_MODEL", f"{code}-deck-model.json")):
        if k not in env and (human / f).exists():
            os.environ[k] = str(human / f)
    res = {"machine": machine(), "format": a.format, "time": time.strftime("%Y-%m-%d %H:%M:%S"),
           "collect": {}, "train": {}, "estimate": {}}
    print(json.dumps(res["machine"], indent=1), flush=True)
    if a.device is None:
        import torch
        a.device = "cuda" if torch.cuda.is_available() else "mps" if torch.backends.mps.is_available() else "cpu"
    if a.real and a.iters is None:
        a.iters = 3 if a.full else 2
    if a.real:
        res["real"] = real(a, env)
        prev = MTG / "data.nosync" / "bench" / f"{res['machine']['host']}-real.json"
        if a.layers and prev.exists():
            # A partial run keeps the other layers' earlier results.
            res["real"] = {**json.loads(prev.read_text()).get("real", {}), **res["real"]}
        res["real_shape"] = {k: getattr(a, k) for k in ("games", "width", "blocks", "residual", "device", "threads")}
        res["estimate"] = {k: {"iters_per_hour": v["iters_per_hour"]} for k, v in res["real"].items()}
        out = MTG / "data.nosync" / "bench" / f"{res['machine']['host']}-real.json"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(res, indent=1))
        print(f"\nwrote {out}")
        return
    games = {"draft": 8, "build": 16, "play": 16} if a.quick else {"draft": 32, "build": 128, "play": 96}
    tmp = Path(tempfile.mkdtemp(prefix="mtg-bench-"))
    try:
        play_spec = play_table = None
        for layer, players in LAYERS:
            b = find_bin(f"mtg-{layer}")
            spec = json.loads(subprocess.run([str(b), "spec"], capture_output=True, text=True, check=True, env=env).stdout)
            table = entity_table(b, tmp / f"{layer}.f32", spec)
            m = Net(spec, residual=True)
            if table is not None:
                m.set_entities(table)
            net = tmp / f"{layer}.safetensors"
            export(m, net, note="bench")
            one = collect(b, net, max(2, games[layer] // 4), players, 1, tmp / f"{layer}-1", env)
            all_ = collect(b, net, games[layer], players, a.threads, tmp / f"{layer}-n", env)
            res["collect"][layer] = {"one": one, "all": all_}
            print(f"{layer:6} collect: 1 thread {one['games_per_s']} games/s; {a.threads} threads "
                  f"{all_['games_per_s']} games/s ({all_['decisions_per_s']} decisions/s)", flush=True)
            if layer == "play":
                play_spec, play_table = spec, table
        for dev in res["machine"]["devices"]:
            try:
                r = train_speed(play_spec, play_table, tmp / "play-n", dev, 5 if a.quick else 30)
                res["train"][dev] = round(r)
                print(f"train on {dev}: {r:.0f} records/s", flush=True)
            except Exception as e:  # a device that fails (memory, drivers) is reported, not fatal
                print(f"train on {dev}: failed ({e})", flush=True)
        best = max(res["train"].values()) if res["train"] else 1
        for layer, _ in LAYERS:
            c = res["collect"][layer]["all"]
            col = a.iter_games / c["games_per_s"]
            upd = a.iter_games * c["decisions_per_game"] * a.epochs / best
            res["estimate"][layer] = {"collect_s": round(col), "update_s": round(upd),
                                      "iters_per_hour": round(3600 / (col + upd), 1)}
        print(f"\nPer PPO iteration of {a.iter_games} games ({a.epochs} epochs, best training device):")
        for layer, e in res["estimate"].items():
            print(f"  {layer:6} collect {e['collect_s']:>5}s  update {e['update_s']:>5}s  -> {e['iters_per_hour']} iterations/hour")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    out = MTG / "data.nosync" / "bench" / f"{res['machine']['host']}.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(res, indent=1))
    print(f"\nwrote {out}")


if __name__ == "__main__":
    main()
