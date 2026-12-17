#!/usr/bin/env python3
"""17Lands reference statistics for one set, for the dashboard's 17Lands page.

    python3.12 mtg/tools/human_reference.py --set FDN \
        [--data mtg/data.nosync/17lands] [--cards mtg/data.nosync/human/fdn-cards.json] \
        [--out mtg/data.nosync/human/fdn-17l-reference.json]

Reads the public PremierDraft draft and game files (CC BY 4.0) and writes, per
card: how often and how early humans take it (ATA: average overall pick, 1-42),
how often it makes the deck, its games-in-hand win rate; per colour pair: share
of decks and win rate; and deck/game shapes (land count, curve, turns,
play/draw win rates, mulligans). The same quantities for our nets come from the
replayed training games (mtg/tools/run_analyze.py), so the two sit side by side.

Descriptive only: nothing here is trained on. Streams the CSVs (minutes);
the output is written atomically at the end.
"""
from __future__ import annotations

import argparse
import csv
import gzip
import json
import os
import sys
import time
from collections import Counter, defaultdict
from pathlib import Path

MTG = Path(__file__).resolve().parents[1]
WUBRG = "WUBRG"

csv.field_size_limit(1 << 24)


def colors_key(s: str) -> str:
    """Canonical WUBRG order; '' for colourless."""
    return "".join(c for c in WUBRG if c in (s or ""))


def draft_stats(path: Path, limit: int) -> dict:
    taken = defaultdict(lambda: [0, 0.0, 0])  # name -> [picks, sum overall pick, first picks]
    seen_p1p1 = Counter()  # name -> times it was in a P1P1 pack
    drafts = set()
    rows = 0
    t0 = time.time()
    with gzip.open(path, "rt", newline="") as f:
        r = csv.reader(f)
        head = next(r)
        ix = {h: i for i, h in enumerate(head)}
        i_pack, i_pick, i_card, i_id = ix["pack_number"], ix["pick_number"], ix["pick"], ix["draft_id"]
        pack_cols = [(i, h[len("pack_card_"):]) for i, h in enumerate(head) if h.startswith("pack_card_")]
        for row in r:
            rows += 1
            pack, pick = int(row[i_pack]), int(row[i_pick])
            overall = pack * 14 + pick + 1
            t = taken[row[i_card]]
            t[0] += 1
            t[1] += overall
            if overall == 1:
                t[2] += 1
                for i, name in pack_cols:
                    if row[i] not in ("", "0"):
                        seen_p1p1[name] += 1
            drafts.add(row[i_id])
            if rows % 500_000 == 0:
                print(f"  draft rows {rows:,} ({time.time() - t0:.0f}s)", flush=True)
            if limit and rows >= limit:
                break
    cards = {n: {"picks": v[0], "ata": round(v[1] / v[0], 2),
                 "p1p1": v[2], "p1p1_seen": seen_p1p1.get(n, 0),
                 "p1p1_rate": round(v[2] / seen_p1p1[n], 4) if seen_p1p1.get(n) else None}
             for n, v in taken.items()}
    return {"drafts": len(drafts), "picks": rows, "cards": cards}


def game_stats(path: Path, cards_meta: dict, limit: int) -> dict:
    games = 0
    by_turns = Counter()
    play = [0, 0]  # on the play: games, wins
    draw = [0, 0]
    mull = Counter()
    deck_seen = {}  # (draft_id, build_index) -> (colors, lands, curve, n_nonland)
    deck_games = defaultdict(lambda: [0, 0])  # colors -> [games, wins]
    gih = defaultdict(lambda: [0, 0])  # name -> [games in hand, wins]
    in_deck = Counter()  # name -> decks containing it
    t0 = time.time()
    with gzip.open(path, "rt", newline="") as f:
        r = csv.reader(f)
        head = next(r)
        ix = {h: i for i, h in enumerate(head)}
        g = lambda row, k: row[ix[k]]
        deck_cols = [(i, h[len("deck_"):]) for i, h in enumerate(head) if h.startswith("deck_")]
        hand_cols = {h[len("opening_hand_"):]: i for i, h in enumerate(head) if h.startswith("opening_hand_")}
        drawn_cols = {h[len("drawn_"):]: i for i, h in enumerate(head) if h.startswith("drawn_")}
        names = sorted(set(hand_cols) & set(drawn_cols))
        for row in r:
            games += 1
            won = g(row, "won") == "True"
            on_play = g(row, "on_play") == "True"
            (play if on_play else draw)[0] += 1
            (play if on_play else draw)[1] += won
            by_turns[min(int(g(row, "num_turns") or 0), 30)] += 1
            mull[min(int(g(row, "num_mulligans") or 0), 3)] += 1
            cols = colors_key(g(row, "main_colors"))
            deck_games[cols][0] += 1
            deck_games[cols][1] += won
            for n in names:
                if row[hand_cols[n]] not in ("", "0") or row[drawn_cols[n]] not in ("", "0"):
                    gih[n][0] += 1
                    gih[n][1] += won
            key = (g(row, "draft_id"), g(row, "build_index"))
            if key not in deck_seen:
                lands, curve, nonland = 0, [0] * 8, 0
                for i, n in deck_cols:
                    c = int(row[i] or 0)
                    if not c:
                        continue
                    in_deck[n] += 1
                    meta = cards_meta.get(n) or {}
                    if meta.get("land"):
                        lands += c
                    else:
                        nonland += c
                        curve[min(int(meta.get("mv", 0)), 7)] += c
                deck_seen[key] = (cols, lands, curve, nonland)
            if games % 200_000 == 0:
                print(f"  game rows {games:,} ({time.time() - t0:.0f}s)", flush=True)
            if limit and games >= limit:
                break
    decks = list(deck_seen.values())
    n = max(len(decks), 1)
    pairs = Counter(d[0] for d in decks)
    lands = Counter(min(max(d[1], 14), 19) for d in decks)
    curve = [round(sum(d[2][k] for d in decks) / n, 3) for k in range(8)]
    return {
        "games": games, "decks": len(decks),
        "turns": {str(k): v for k, v in sorted(by_turns.items())},
        "mean_turns": round(sum(k * v for k, v in by_turns.items()) / max(games, 1), 3),
        "win_on_play": round(play[1] / max(play[0], 1), 4), "win_on_draw": round(draw[1] / max(draw[0], 1), 4),
        "mulligans": {str(k): round(v / max(games, 1), 4) for k, v in sorted(mull.items())},
        "colors": {c: {"deck_share": round(pairs[c] / n, 4), "games": deck_games[c][0],
                       "win": round(deck_games[c][1] / max(deck_games[c][0], 1), 4)} for c in sorted(pairs, key=lambda c: -pairs[c])},
        "lands": {str(k): round(v / n, 4) for k, v in sorted(lands.items())},
        "mean_lands": round(sum(d[1] for d in decks) / n, 3),
        "curve": curve,
        "cards": {nm: {"gih_games": v[0], "gih_wr": round(v[1] / v[0], 4) if v[0] else None,
                       "deck_rate": round(in_deck[nm] / n, 4)} for nm, v in gih.items()},
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="FDN")
    ap.add_argument("--data", default=str(MTG / "data.nosync" / "17lands"))
    ap.add_argument("--cards", default=None, help="mtg-17l cards JSON (land, mv); default data.nosync/human/<set>-cards.json")
    ap.add_argument("--out", default=None)
    ap.add_argument("--limit", type=int, default=0, help="rows per file (testing)")
    a = ap.parse_args()
    s = a.set.upper()
    cards_meta = json.loads(Path(a.cards or MTG / "data.nosync" / "human" / f"{s.lower()}-cards.json").read_text())
    # 17Lands writes "Name, Title" without the comma in column headers? It
    # keeps it in the pick column and the headers alike; match on the name.
    d = Path(a.data)
    print(f"{s}: draft data...", flush=True)
    dr = draft_stats(d / f"draft_data_public.{s}.PremierDraft.csv.gz", a.limit)
    print(f"{s}: game data...", flush=True)
    gm = game_stats(d / f"game_data_public.{s}.PremierDraft.csv.gz", cards_meta, a.limit)
    cards = {}
    for n in set(dr["cards"]) | set(gm["cards"]):
        cards[n] = {**dr["cards"].get(n, {}), **gm["cards"].get(n, {}),
                    "colors": (cards_meta.get(n) or {}).get("colors"), "land": (cards_meta.get(n) or {}).get("land")}
    out = {"set": s, "source": "17Lands public datasets (CC BY 4.0), PremierDraft", "made": time.strftime("%F %T"),
           "drafts": dr["drafts"], "picks": dr["picks"], **{k: v for k, v in gm.items() if k != "cards"}, "cards": cards}
    dst = Path(a.out or MTG / "data.nosync" / "human" / f"{s.lower()}-17l-reference.json")
    tmp = dst.with_name(dst.name + ".tmp")
    tmp.write_text(json.dumps(out))
    os.replace(tmp, dst)
    print(f"wrote {dst}: {dr['drafts']:,} drafts, {gm['games']:,} games, {len(cards)} cards")


if __name__ == "__main__":
    sys.exit(main())
