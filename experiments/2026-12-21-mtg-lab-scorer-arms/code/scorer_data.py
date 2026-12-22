#!/usr/bin/env python3
# Copied verbatim from mtg/tools/scorer_data.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Scorer label batches as compact arrays, for the deck-strength studies
(mtg/research/bridge2/02-scorer.md).

usage: python3.12 mtg/tools/scorer_data.py OUT.npz GEN_DIR [GEN_DIR...]

Reads every finished batch of scorer_gen.py output (GEN_DIR/bNNNNN with a
`done` file) and writes one npz:
  names   card names (columns of deck / pool), basics last
  deck    uint8 [N, C]  the 40-card deck, as counts
  pool    uint8 [N, C]  the seat's picks, as counts
  who     uint8 [N]     drafter: index into `drafters` (H heuristic, P the
                        pretrained pick net, P1 the same sampled at T=1,
                        D the trained drafter, D1 the same at T=1)
  s_gen   float32 [N]   S*(pool) under the scorer the batch was built with
  batch   int32 [N]     batch number, unique over all GEN_DIRs
  src     uint8 [N]     which GEN_DIR (index into `dirs`)
  games   int32 [G, 4]  deck a (seat 0), deck b (seat 1), result for a
                        (2 win, 1 draw, 0 loss), batch
Decks of one batch share their packs in groups of 8 rotations, so a split
that must not leak goes by batch.
"""
import json
import sys
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
DRAFTERS = ["H", "P", "P1", "D", "D1"]


def card_names():
    cards = json.loads((REPO / "mtg/data.nosync/human/fdn-cards.json").read_text())
    names = sorted(c for c in cards if c not in BASICS) + BASICS
    return names, cards


def kind(spec: str) -> str:
    """The drafter's short name from its arena spec."""
    if spec.startswith("bot:heuristic"):
        return "H"
    base = "P" if "fdn-pick" in spec else "D"
    return base + ("1" if spec.endswith("@1") else "")


def main():
    out, dirs = sys.argv[1], sys.argv[2:]
    names, _ = card_names()
    col = {c: i for i, c in enumerate(names)}
    deck, pool, who, s_gen, batch, src, games = [], [], [], [], [], [], []
    off = nb = 0
    unknown = set()
    for di, d in enumerate(dirs):
        for done in sorted(Path(d).glob("b*/done")):
            b = done.parent
            rows = [json.loads(l) for l in (b / "pools.jsonl").open()]
            n = len(rows)
            D, P = np.zeros((n, len(names)), np.uint8), np.zeros((n, len(names)), np.uint8)
            for r, q in enumerate(rows):
                for m, cs in ((D, q["deck"]), (P, q["picks"])):
                    for c in cs:
                        if c in col:
                            m[r, col[c]] += 1
                        else:
                            unknown.add(c)
            deck.append(D); pool.append(P)
            who.append(np.array([DRAFTERS.index(kind(q["drafter"])) for q in rows], np.uint8))
            s_gen.append(np.array([q["score"] for q in rows], np.float32))
            batch.append(np.full(n, nb, np.int32)); src.append(np.full(n, di, np.uint8))
            g = [json.loads(l) for l in (b / "games.jsonl").open()]
            games.append(np.array([(x["a"] + off, x["b"] + off, int(round(2 * x["win_a"])), nb) for x in g], np.int32))
            off += n; nb += 1
        print(d, "batches so far", nb, "decks", off, flush=True)
    if unknown:
        print("cards not in the card table:", sorted(unknown))
    np.savez_compressed(out, names=np.array(names), deck=np.concatenate(deck), pool=np.concatenate(pool), who=np.concatenate(who),
                        s_gen=np.concatenate(s_gen), batch=np.concatenate(batch), src=np.concatenate(src), games=np.concatenate(games),
                        drafters=np.array(DRAFTERS), dirs=np.array([str(x) for x in dirs]))
    print("wrote", out)


if __name__ == "__main__":
    main()
