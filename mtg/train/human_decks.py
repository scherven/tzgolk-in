#!/usr/bin/env python3
"""Human decks and pools from 17Lands (CC BY 4.0) for the build and play
layers (ai/src/ctx.rs reads them via MTG_HUMAN_DECKS / MTG_HUMAN_POOLS).

    python3.12 train/human_decks.py --set FDN --data data.nosync/17lands \
        --holdout-from 2024-12-06 --holdout-every 20 --out data.nosync/human/fdn

Writes OUT-decks.jsonl ({"deck": [...names], "games", "wins"}: one per
submitted build, its maindeck at its first game) and OUT-pools.jsonl
({"pool": [...]}: each draft's final pool). Held-out drafts (the same split
as `mtg-17l picks` and human_deck_strength.py) are left out: they stay
comparison data.
"""
import argparse
import json
import os
from pathlib import Path

import pandas as pd


def fnv(s: str) -> int:
    h = 0xcbf29ce484222325
    for b in s.encode():
        h ^= b
        h = (h * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return h


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", required=True)
    ap.add_argument("--data", type=Path, required=True)
    ap.add_argument("--event", default="PremierDraft")
    ap.add_argument("--holdout-from", default="2024-12-06")
    ap.add_argument("--holdout-every", type=int, default=20)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()

    def held(d, t):
        return t >= a.holdout_from or (a.holdout_every > 0 and fnv(d) % a.holdout_every == 0)

    g = a.data / f"game_data_public.{a.set}.{a.event}.csv.gz"
    cols = pd.read_csv(g, nrows=0).columns
    deck_cols = [c for c in cols if c.startswith("deck_")]
    builds = {}
    for ch in pd.read_csv(g, usecols=["draft_id", "draft_time", "build_index", "won"] + deck_cols, chunksize=50000):
        D = ch[deck_cols].to_numpy()
        for i, (d, t, bi, won) in enumerate(zip(ch["draft_id"].astype(str), ch["draft_time"].astype(str),
                                               ch["build_index"], ch["won"])):
            if held(d, t):
                continue
            k = (d, int(bi))
            if k not in builds:
                deck = [c[5:] for j, c in enumerate(deck_cols) for _ in range(int(D[i, j]))]
                builds[k] = {"deck": deck, "games": 0, "wins": 0}
            builds[k]["games"] += 1
            builds[k]["wins"] += int(bool(won))
    tmp = Path(a.out + "-decks.jsonl.tmp")
    with open(tmp, "w") as f:
        for v in builds.values():
            if len(v["deck"]) >= 40:
                f.write(json.dumps(v) + "\n")
    os.replace(tmp, a.out + "-decks.jsonl")
    print(f"decks: {len(builds)}", flush=True)

    dd = a.data / f"draft_data_public.{a.set}.{a.event}.csv.gz"
    cols = pd.read_csv(dd, nrows=0).columns
    pool_cols = [c for c in cols if c.startswith("pool_")]
    last = {}
    for ch in pd.read_csv(dd, usecols=["draft_id", "draft_time", "pack_number", "pick_number", "pick"] + pool_cols,
                          chunksize=100000):
        ch = ch[ch["pack_number"] == 2]
        P = ch[pool_cols].to_numpy()
        for i, (d, t, pn, pick) in enumerate(zip(ch["draft_id"].astype(str), ch["draft_time"].astype(str),
                                                ch["pick_number"], ch["pick"])):
            if held(d, t):
                continue
            # Keep each draft's latest pick (the final pool).
            if d not in last or pn > last[d][0]:
                last[d] = (pn, i, P[i], pick)
        last = {d: (pn, 0, row, pick) for d, (pn, _, row, pick) in last.items()}
    tmp = Path(a.out + "-pools.jsonl.tmp")
    with open(tmp, "w") as f:
        for _, _, row, pick in last.values():
            pool = [c[5:] for j, c in enumerate(pool_cols) for _ in range(int(row[j]))] + [pick]
            f.write(json.dumps({"pool": pool}) + "\n")
    os.replace(tmp, a.out + "-pools.jsonl")
    print(f"pools: {len(last)}")


if __name__ == "__main__":
    main()
