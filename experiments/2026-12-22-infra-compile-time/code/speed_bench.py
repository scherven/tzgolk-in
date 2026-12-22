#!/usr/bin/env python3.12
"""Do the builds of compile_bench.py play the same games, and how fast? Resumable: one JSON line per run.

  speed_bench.py [--variants release,iter,...] [--rounds 3] [--games 150]

Per round every build plays the same self-play games (final play net, FDN, one thread), in an order that turns from round to round; also a
small draft run (final drafter). /usr/bin/time -l gives cycles and instructions, which other load on the Mac disturbs little.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, sys, time
from pathlib import Path

REPO = next(p for p in Path(__file__).resolve().parents if (p / "selfplay").is_dir() and (p / "mtg").is_dir())
D = REPO / "mtg/data.nosync"
OUT = D / "lab/compile"
ENV = {**os.environ, "MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": str(D / "runs/bridge/decks/current.jsonl"),
       "MTG_DECK_MODEL": str(D / "bridge/s-current.json"), "MTG_PHASE": str(REPO / "mtg/phase.nosync"), "MTG_MAX_GAME_SECS": "1000", "MTG_DRAFT_POOLS": str(REPO / "mtg/data/draft-pools.json")}
WORK = {"play": ("mtg-play", D / "runs/bridge-play/nets/i01960.safetensors", 2, 1), "draft": ("mtg-draft", D / "runs/bridge-draft/nets/i03080.safetensors", 8, 8)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--variants", default="")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--first", type=int, default=0, help="number of the first round")
    ap.add_argument("--games", type=int, default=300)
    a = ap.parse_args()
    vs = a.variants.split(",") if a.variants else sorted(p.name[4:] for p in OUT.glob("bin-*"))
    res = OUT / "speed.jsonl"
    rows = [json.loads(l) for l in open(res)] if res.exists() else []
    start = {(r["variant"], r["work"]) for r in rows if r["round"] == "start"}
    done = {(r["variant"], r["work"], r["round"], r["games"]) for r in rows}
    for k in range(a.first, a.first + a.rounds):
        for w, (exe, net, players, div) in WORK.items():
            for v in vs[k % len(vs):] + vs[:k % len(vs)]:
                g = max(8, a.games // div)
                if (v, w, k, g) in done or not (OUT / f"bin-{v}" / exe).exists():
                    continue
                f = OUT / "speed-games"
                shutil.rmtree(f, ignore_errors=True)
                p = subprocess.run(["/usr/bin/time", "-l", str(OUT / f"bin-{v}" / exe), "collect", "--net", str(net), "--games", str(g), "--players", str(players),
                                    "--seed", str(900 + k), "--threads", "1", "--out", str(f)], env=ENV, capture_output=True, text=True)
                if p.returncode == 0 and (v, w) not in start:   # what starting up costs, to take off
                    start.add((v, w))
                    s = subprocess.run(["/usr/bin/time", "-l", str(OUT / f"bin-{v}" / exe), "spec"], env=ENV, capture_output=True, text=True)
                    row = {"variant": v, "work": w, "round": "start", "games": 0, **{x: int(re.search(rf"(\d+)\s+{y}", s.stderr)[1]) for x, y in (("cycles", "cycles elapsed"), ("instr", "instructions retired"))}}
                    open(res, "a").write(json.dumps(row) + "\n")
                if p.returncode:
                    sys.exit(f"{v} {w}: {p.stderr[-600:]}")
                n = lambda s: int(re.search(rf"(\d+)\s+{s}", p.stderr)[1])
                r = {"variant": v, "work": w, "round": k, "games": g, "cycles": n("cycles elapsed"), "instr": n("instructions retired"),
                     "cpu": float(re.search(r"([\d.]+) user", p.stderr)[1]), "sha": hashlib.sha1(b"".join(q.read_bytes() for q in sorted(f.glob("games-*")))).hexdigest()[:12], "ended": time.strftime("%F %T")}
                print(r, flush=True)
                open(res, "a").write(json.dumps(r) + "\n")


if __name__ == "__main__":
    main()
