"""Share one PPO iteration's game collection with other computers.

The computer that owns a run (tools/trainctl.py) keeps doing the update; each
iteration it hands a share of the games to the run's helpers (RUN/helpers.json,
set from the dashboard or `trainctl.py helpers RUN pc ...`). A helper plays its
share with the same net and the same collect options on its own build, and
returns the shards and game logs; they are merged into the iteration directory
as if one collect had made them. Shares follow each computer's measured speed
(RUN/helper-rates.json) so all finish together. A helper that fails or is late
has its games played here instead, and one that failed is left out for 5
minutes.

Off unless RUN/helpers.json lists someone; not used by search runs.
"""
from __future__ import annotations

import io
import json
import os
import re
import shutil
import sys
import tarfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

DROP = {"--out", "--games", "--seed", "--threads"}  # set per computer
DOWN_FOR = 300  # seconds a helper that failed is left out
ABS = re.compile(r"(^|[=,:~])(/|[A-Za-z]:[\\/])")


def me() -> str:
    return os.environ.get("TRAINCTL_MACHINE", "")


def helpers_for(run: Path) -> list[str]:
    try:
        hs = json.loads((run / "helpers.json").read_text()).get("helpers", [])
    except (OSError, ValueError):
        return []
    return [h for h in hs if h and h != me()]


def portable_args(cmd: list[str], run: Path) -> list[str] | None:
    """The collect options with run paths as {run}/..., or None when an option
    names a file outside the run (a helper could not find it)."""
    args, skip = [], False
    for x in cmd[2:]:  # after the binary and "collect"
        if skip:
            skip = False
            continue
        if x in DROP:
            skip = True
            continue
        y = x.replace(str(run), "{run}")
        if ABS.search(re.sub(r"\{run\}/[^,~\s]*", "", y)):
            return None
        args.append(y)
    return args


class Share:
    def __init__(self, run: Path, it: int, local_games: int, plan: dict, threads: list, results: dict):
        self.run, self.it, self.local_games, self.plan = run, it, local_games, plan
        self.threads, self.results = threads, results


def rates(run: Path) -> dict:
    try:
        return json.loads((run / "helper-rates.json").read_text())
    except (OSError, ValueError):
        return {}


def start(run: Path, cmd: list[str], it: int, seed: int, total: int, spec: dict, helpers: list[str],
          log) -> Share | None:
    """Send the helpers their shares (in the background) and return the
    number of games to play here, or None to collect alone this iteration."""
    args = portable_args(cmd, run)
    if args is None:
        log(f"shared collect: an option names a file outside the run; collecting alone ({' '.join(cmd[2:])[:300]})")
        return None
    r = rates(run)
    down = r.pop("down", {})
    skipped = [h for h in helpers if time.time() - down.get(h, 0) < DOWN_FOR]
    helpers = [h for h in helpers if h not in skipped]
    if not helpers:
        return None
    known = [v for v in r.values() if v > 0]
    guess = sum(known) / len(known) if known else 1.0  # a computer not measured yet: the average
    speed = {"": r.get("", guess), **{h: r.get(h, guess) for h in helpers}}
    tot = sum(speed.values())
    plan = {h: int(total * speed[h] / tot) for h in helpers}
    plan = {h: n for h, n in plan.items() if n >= 1}
    local = total - sum(plan.values())
    if not plan or local < 1:
        return None
    bin_name = Path(cmd[0]).name.removesuffix(".exe")
    # "sources": a helper plays only with a program built from the same text as this one (Node.helper_collect).
    want = {k: spec[k] for k in ("game", "rules_version", "encoder_version", "d_obs", "n_actions", "sources") if k in spec}
    results: dict = {}
    import trainctl  # tools/trainctl.py

    def go(k: int, h: str, n: int):
        t = time.time()
        try:
            tar = trainctl.remote_collect(h, {"run": run.name, "owner": me(), "iter": it, "bin": bin_name,
                                              "args": args, "games": n, "seed": seed * 1009 + k + 1, "spec": want},
                                          timeout=6 * 3600)
            results[h] = (tar, time.time() - t)
        except Exception as e:
            results[h] = (e, time.time() - t)
    threads = []
    for k, (h, n) in enumerate(sorted(plan.items())):
        th = threading.Thread(target=go, args=(k, h, n), daemon=True)
        th.start()
        threads.append(th)
    log(f"shared collect: here {local}, " + ", ".join(f"{h} {n}" for h, n in plan.items()) + " games")
    return Share(run, it, local, plan, threads, results)


def _merge(dones: list[dict], wall: float) -> dict:
    out = dict(dones[0])
    g = [d.get("games", 0) for d in dones]
    G = max(sum(g), 1)
    out["games"] = sum(g)
    out["records"] = sum(d.get("records", 0) for d in dones)
    out["threads"] = sum(d.get("threads", 0) for d in dones)
    out["secs"] = wall
    out["games_per_s"] = out["games"] / max(wall, 1e-9)
    out["mean_score"] = sum(d.get("mean_score", 0.0) * n for d, n in zip(dones, g)) / G

    def wavg(key, wkey):
        w = [d.get(wkey, 0) for d in dones]
        return sum(d.get(key, 0.0) * x for d, x in zip(dones, w)) / max(sum(w), 1)
    for key, wkey in (("plan_margin", "plan_games"), ("opp_margin", "opp_games"), ("opp_seat_margin", "opp_games")):
        out[key] = wavg(key, wkey)
    for key in ("plan_games", "plan_forced", "opp_games", "explore_games", "start_games"):
        out[key] = sum(d.get(key, 0) for d in dones)
    seats = [d.get("style_seats") or [] for d in dones]
    if any(seats):
        k = max(len(s) for s in seats)
        tot = [sum(s[i] if i < len(s) else 0 for s in seats) for i in range(k)]
        out["style_seats"] = tot
        def m(d, i):  # a slot with no seats reports null
            v = (d.get("style_margin") or [])
            return v[i] if i < len(v) and v[i] is not None else 0.0
        out["style_margin"] = [sum(m(d, i) * (s[i] if i < len(s) else 0) for d, s in zip(dones, seats)) / max(tot[i], 1)
                               for i in range(k)]
    return out


def absorb(d: Path, part: Path, base: int) -> dict:
    """Move another collect's output (PART) into the iteration directory D,
    renumbering its shards and game logs from BASE. Returns its done."""
    hd = json.loads((part / "done").read_text())
    for p in sorted(part.glob("s[0-9]*")):
        os.replace(p, d / f"s{base + int(p.name[1:]):03d}")
    for p in sorted(part.glob("games-*.bin.zst")):
        os.replace(p, d / f"games-{base + int(p.name[6:-8]):03d}.bin.zst")
    if (part / "notes.jsonl").exists():
        with open(d / "notes.jsonl", "ab") as f:
            f.write((part / "notes.jsonl").read_bytes())
    shutil.rmtree(part, ignore_errors=True)
    return hd


def top_up(d: Path, cmd: list[str], games: int, seed: int, log) -> None:
    """Play here the games a failed or late helper didn't, so the iteration
    keeps its size, and merge them into d/done."""
    part = d / "_topup"
    shutil.rmtree(part, ignore_errors=True)
    c = list(cmd)
    for flag, val in (("--out", str(part)), ("--games", str(games)), ("--seed", str(seed))):
        c[c.index(flag) + 1] = val
    import subprocess
    t = time.time()
    r = subprocess.run(c, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    if r.returncode != 0 or not (part / "done").exists():
        log(f"shared collect: top-up failed ({r.stderr[-300:]}); going on with fewer games")
        return
    done = json.loads((d / "done").read_text())
    by = done.pop("by_machine", {})
    hd = absorb(d, part, 900)
    merged = _merge([done, hd], done.get("secs", 0) + time.time() - t)
    here = me() or "here"
    merged["by_machine"] = {**by, here: by.get(here, 0) + hd["games"]}
    tmpf = d / "done.tmp"
    tmpf.write_text(json.dumps(merged))
    os.replace(tmpf, d / "done")
    log(f"shared collect: played {games} missing games here")


def finish(share: Share, d: Path, local_secs: float, log) -> dict:
    """Wait for the helpers (up to a deadline), merge their output into d,
    rewrite d/done, and update the speed estimates. Returns the merged done."""
    share.local_end = time.time()
    t_end = time.time() + max(30.0, 0.75 * local_secs)
    for th in share.threads:
        th.join(max(0.0, t_end - time.time()))
    local = json.loads((d / "done").read_text())
    dones, used, r = [local], {"": local["games"]}, rates(share.run)
    down, missing = r.pop("down", {}), 0
    def ema(key, rate):
        r[key] = 0.5 * r[key] + 0.5 * rate if key in r else rate
    # Speeds from each collect's own play time (start-up excluded on both sides).
    ema("", local["games"] / max(local.get("secs", local_secs), 1e-9))
    for k, h in enumerate(sorted(share.plan)):
        res = share.results.get(h)
        if res is None:
            log(f"shared collect: {h} was late; its games are played here instead")
            missing += share.plan[h]
            if h in r:
                r[h] *= 0.5  # give it less next time
            continue
        tar, secs = res
        if isinstance(tar, Exception):
            log(f"shared collect: {h} failed ({str(tar)[:300]}); its games are played here instead")
            missing += share.plan[h]
            down[h] = time.time()
            continue
        tmp = d / f"_from_{h}"
        shutil.rmtree(tmp, ignore_errors=True)
        with tarfile.open(fileobj=io.BytesIO(tar)) as t:
            t.extractall(tmp, filter="data")
        hd = absorb(d, tmp, 100 * (k + 1))
        dones.append(hd)
        used[h] = hd["games"]
        ema(h, hd["games"] / max(hd.get("secs", secs), 1e-9))
    merged = _merge(dones, local_secs + max(0.0, time.time() - share.local_end))
    merged["by_machine"] = {(k or me() or "here"): v for k, v in used.items()}
    tmpf = d / "done.tmp"
    tmpf.write_text(json.dumps(merged))
    os.replace(tmpf, d / "done")
    merged["missing"] = missing
    tmpr = share.run / "helper-rates.json.tmp"
    tmpr.write_text(json.dumps({**r, "down": down}))
    os.replace(tmpr, share.run / "helper-rates.json")
    return merged
