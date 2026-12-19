#!/usr/bin/env python3
"""Card quality measured from our own self-play: the 17Lands statistics, but
computed on room games (no human data anywhere).

For every game and seat: the cards it held (opening hand or drawn, from the
record's `drawn`), its deck, and whether it won. Per card:
- gih_wr: win rate of games where the card was held;
- gns_wr: win rate of games where it was in the deck but never held;
- iwd: gih_wr - gns_wr (17Lands' "improvement when drawn");
- deck_rate: share of decks that play it.

usage: python3.12 mtg/tools/selfplay_gih.py ROOMS.jsonl... --out FILE.json
"""
import argparse, json
from collections import defaultdict
from pathlib import Path

BASICS = {"Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("rooms", nargs="+")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    held = defaultdict(lambda: [0, 0])  # card -> [games, wins]
    unseen = defaultdict(lambda: [0, 0])
    decks = defaultdict(int)
    n_games = n_decks = 0
    for path in a.rooms:
        with open(path) as fh:
            for line in fh:
                if not line.strip():
                    continue
                d = json.loads(line)
                for deck in d["decks"]:
                    if deck:
                        n_decks += 1
                        for c in set(deck) - BASICS:
                            decks[c] += 1
                for m in d["matches"]:
                    for g in m["games"]:
                        if g.get("winner") is None or g["winner"] not in g["seats"]:
                            continue  # draws and unfinished games
                        n_games += 1
                        for i, seat in enumerate(g["seats"]):
                            won = int(g["winner"] == seat)
                            h = set(g["drawn"][i]) - BASICS
                            for c in h:
                                held[c][0] += 1; held[c][1] += won
                            for c in set(d["decks"][seat]) - BASICS - h:
                                unseen[c][0] += 1; unseen[c][1] += won
    res = {}
    for c in set(held) | set(unseen):
        gh, wh = held.get(c, [0, 0]); gu, wu = unseen.get(c, [0, 0])
        gih = wh / gh if gh else None; gns = wu / gu if gu else None
        res[c] = {"gih_games": gh, "gih_wr": gih and round(gih, 4), "gns_games": gu, "gns_wr": gns and round(gns, 4),
                  "iwd": round(gih - gns, 4) if gih is not None and gns is not None else None,
                  "deck_rate": round(decks[c] / max(1, n_decks), 4)}
    Path(a.out).write_text(json.dumps({"sources": a.rooms, "games": n_games, "decks": n_decks, "cards": res}))
    print(f"{n_games} games, {n_decks} decks, {len(res)} cards -> {a.out}")


if __name__ == "__main__":
    main()
