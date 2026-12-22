#!/usr/bin/env python3
"""Self-play training shards from one play net, in resumable chunks.

usage: MTG_FORMAT=... MTG_HUMAN_DECKS=... python3.12 mtg/tools/gen_selfplay.py \
           --bin MTG-PLAY --net NET --out DIR [--games 20000] [--chunk 1000]
           [--threads 6] [--seed 1] [-- EXTRA COLLECT ARGS]

DIR/cNNN is one `collect` output (selfplay/src/records.rs; load it with
selfplay/train/shards.py load_iteration); finished chunks have a `done` file
and are skipped on a rerun, so stopping loses at most one chunk. DIR/spec.json
is the game's spec. DIR/meta.json names the net, binary and seed; a rerun with
other settings refuses to mix with them.
"""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--net", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--games", type=int, default=20000)
    ap.add_argument("--chunk", type=int, default=1000)
    ap.add_argument("--threads", type=int, default=6)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("extra", nargs=argparse.REMAINDER)
    a = ap.parse_args()
    extra = a.extra[1:] if a.extra[:1] == ["--"] else a.extra
    a.out.mkdir(parents=True, exist_ok=True)
    meta = {"net": a.net, "bin": a.bin, "seed": a.seed, "chunk": a.chunk, "extra": extra}
    f = a.out / "meta.json"
    if f.exists() and json.loads(f.read_text()) != meta:
        sys.exit(f"{f} has other settings: {f.read_text()}")
    f.write_text(json.dumps(meta))
    (a.out / "spec.json").write_text(subprocess.run([a.bin, "spec"], check=True, capture_output=True, text=True).stdout)
    n = a.games // a.chunk
    for c in range(n):
        d = a.out / f"c{c:03d}"
        if (d / "done").exists():
            continue
        shutil.rmtree(d, ignore_errors=True)
        subprocess.run([a.bin, "collect", "--net", a.net, "--out", str(d), "--games", str(a.chunk), "--players", "2",
                        "--threads", str(a.threads), "--seed", str(a.seed * 1_000_003 + c), *extra], check=True)
        r = json.loads((d / "done").read_text())
        print(f"chunk {c + 1}/{n}: {r['records']} decisions, {r['games_per_s']:.1f} games/s", flush=True)


if __name__ == "__main__":
    main()
