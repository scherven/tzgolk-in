#!/usr/bin/env python3
"""Per-card 17Lands reference numbers for a set, from its public game data:
GIH WR (win rate of games where the card was in the opening hand or drawn)
and the share of decks that play it. Used ONLY as an evaluation target for
the heuristic lab: nothing is fitted to it.

usage: python3.12 mtg/tools/l17_gih.py SET [--event PremierDraft] [--out FILE]
default out: mtg/data.nosync/human/SET-gih.json
"""
import argparse, json
from pathlib import Path

import numpy as np
import pandas as pd

REPO = Path(__file__).resolve().parents[2]
D = REPO / "mtg/data.nosync"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("set")
    ap.add_argument("--event", default="PremierDraft")
    ap.add_argument("--out")
    a = ap.parse_args()
    src = D / f"17lands/game_data_public.{a.set}.{a.event}.csv.gz"
    out = Path(a.out) if a.out else D / f"human/{a.set}-gih.json"
    head = pd.read_csv(src, nrows=0).columns
    names = [c[len("drawn_"):] for c in head if c.startswith("drawn_")]
    cols = ["won"] + [f"opening_hand_{n}" for n in names] + [f"drawn_{n}" for n in names] + [f"deck_{n}" for n in names]
    games = np.zeros(len(names)); wins = np.zeros(len(names)); decked = np.zeros(len(names)); total = 0
    for ch in pd.read_csv(src, usecols=cols, chunksize=100_000, dtype={c: np.float32 for c in cols[1:]}):
        won = ch["won"].astype(str).str.lower().isin(["true", "1", "1.0"]).to_numpy().astype(np.float32)
        held = ch[[f"opening_hand_{n}" for n in names]].to_numpy() + ch[[f"drawn_{n}" for n in names]].to_numpy()
        h = held > 0
        games += h.sum(0); wins += (h * won[:, None]).sum(0)
        decked += (ch[[f"deck_{n}" for n in names]].to_numpy() > 0).sum(0)
        total += len(ch)
    res = {n: {"gih_games": int(g), "gih_wr": round(float(w / g), 4) if g else None, "deck_rate": round(float(d / total), 4)}
           for n, g, w, d in zip(names, games, wins, decked)}
    dsrc = D / f"17lands/draft_data_public.{a.set}.{a.event}.csv.gz"
    if dsrc.exists():  # ATA: mean pick position (1-based within the pack) when taken
        tot, cnt = {}, {}
        for ch in pd.read_csv(dsrc, usecols=["pick", "pick_number"], chunksize=1_000_000):
            g = ch.groupby("pick")["pick_number"].agg(["sum", "count"])
            for n, row in g.iterrows():
                tot[n] = tot.get(n, 0) + row["sum"]; cnt[n] = cnt.get(n, 0) + row["count"]
        for n, r in res.items():
            if cnt.get(n):
                r["ata"] = round(float(tot[n] / cnt[n]) + 1, 3)
                r["picks"] = int(cnt[n])
    out.write_text(json.dumps({"set": a.set, "source": f"17Lands public game data ({a.event}), CC BY 4.0", "games": total, "cards": res}))
    print(f"{a.set}: {total} games, {len(names)} cards -> {out}")


if __name__ == "__main__":
    main()
