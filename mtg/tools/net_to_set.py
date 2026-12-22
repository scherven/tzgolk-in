#!/usr/bin/env python3
"""Carry a play, pick or build net to another card list, card by card.

usage: python3.12 mtg/tools/net_to_set.py --net IN.safetensors --to set:DSK --out OUT.safetensors
           [--fill zero|mean|near|random] [--forget] [--text on|mean] [--no-score]
           [--k 8] [--temp 0.1] [--seed 1] [--cache DIR]
           [--names-bin MTG-17L] [--table-bin MTG-PLAY]

A net trained on one set can't load on another: its policy and sparse layers
have one row per card id, and its metadata names the set. This writes a copy
with the target's sizes and name. Everything that isn't per card (trunk, text
encoder, action features, positional actions, value heads) is copied as it is.

Cards are matched by name. A card both lists hold keeps its rows. A new card
has no rows, so --fill decides:
  zero    zeros: the text encoder alone describes it
  mean    the average row of the source's cards (per zone, per action kind)
  near    a weighted average over the --k source cards with the most similar
          rules text (cosine similarity of the card table's rows; --temp: how
          sharply the weights favour the nearest)
  random  a random source card's rows (a control: wrong cards)

Controls and tests:
  --forget       treat every card as new except the basic lands, also those
                 the source knows. With --to = the source's own set this shows
                 what the per-card rows are worth; `near` never uses a card's
                 own rows, so it is a leave-one-out test.
  --text mean    replace the text encoder's output by its average over the
                 source's cards, so it can't tell cards apart. With --fill
                 mean --forget the net sees no card identity at all.
  --no-score     a play net gets the same heuristic score for every option
                 (action byte 66, play.rs), its average in c08's games. Played
                 against the original this shows how much the net leans on it:
                 c08 falls from 0.77 to 0.48 against the heuristic bot on FDN.

Only play-time nets (.safetensors) are carried: a PPO run started from one
(--init) begins with fresh critic and auxiliary heads.
Card names come from `mtg-17l cards`, the card table from `mtg-play entities`
(both with MTG_FORMAT set); --cache keeps them between calls.
"""
import argparse
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from safetensors import safe_open
from safetensors.numpy import save_file

REPO = Path(__file__).resolve().parents[2]
BASICS = ("Plains", "Island", "Swamp", "Mountain", "Forest")
# layer: (first card action id, action kinds per card, zones per card)
LAYERS = {"mtg-play": (64, 8, 14), "mtg-draft": (0, 1, 3), "mtg-build": (0, 1, 2)}
SCORE, SCORE_MEAN = 66, 42.4 / 16  # byte of the heuristic's score, and its scaled average


def card_list(fmt: str, a) -> tuple[list[str], np.ndarray]:
    """Names in id order ([0] is "" for unknown cards and tokens) and the
    card table, one row per id (the format's summary row is left out)."""
    d = Path(a.cache) if a.cache else Path(tempfile.mkdtemp())
    d.mkdir(parents=True, exist_ok=True)
    key = "".join(c if c.isalnum() else "-" for c in fmt)
    names_f, table_f = d / f"names-{key}.json", d / f"table-{key}.f32"
    env = {**os.environ, "MTG_FORMAT": fmt}
    for v in ("MTG_EVENTS", "MTG_HUMAN_DECKS", "MTG_HUMAN_POOLS", "MTG_DECK_MODEL"):
        env.pop(v, None)
    if not names_f.exists():
        out = subprocess.run([a.names_bin, "cards"], env=env, capture_output=True, text=True, check=True).stdout
        names_f.write_text(json.dumps(sorted(json.loads(out), key=lambda s: s.encode())))
    if not table_f.exists():
        subprocess.run([a.table_bin, "entities", str(table_f)], env=env, capture_output=True, check=True)
    names = [""] + json.loads(names_f.read_text())
    t = np.fromfile(table_f, dtype=np.float32)
    if len(t) % (len(names) + 1):
        sys.exit(f"{fmt}: the card table doesn't have {len(names) + 1} rows")
    return names, t.reshape(len(names) + 1, -1)[:-1]


def nearest(target: np.ndarray, source: np.ndarray, k: int, temp: float, ban: np.ndarray) -> np.ndarray:
    """[target cards, source cards] weights: softmax of cosine similarity over
    the k nearest. Columns are scaled by rarity (idf) so common words count
    less. ban[i, j]: j may not describe i."""
    idf = np.log((1 + len(source)) / (1 + (source != 0).sum(0))) + 0.1
    def unit(x):
        x = np.sign(x) * np.sqrt(np.abs(x)) * idf
        return x / (np.linalg.norm(x, axis=1, keepdims=True) + 1e-9)
    with np.errstate(all="ignore"):
        sim = unit(target) @ unit(source).T
    sim[ban] = -9
    w = np.zeros_like(sim)
    top = np.argsort(-sim, axis=1)[:, :k]
    s = np.take_along_axis(sim, top, 1)
    e = np.exp((s - s[:, :1]) / temp) * (s > -9)
    np.put_along_axis(w, top, e / e.sum(1, keepdims=True), 1)
    return w


def carry(sd: dict, meta: dict, src: tuple, dst: tuple, a) -> tuple[dict, dict, dict]:
    """-> (tensors, metadata, facts) of the net on the target's card list."""
    layer, _, old = meta["game"].partition(":")
    off, kinds, zones = LAYERS[layer]
    (sn, st), (tn, tt) = src, dst
    if int(meta["n_actions"]) != off + kinds * len(sn) or int(meta["n_sparse"]) != zones * len(sn):
        sys.exit(f"{old} has {len(sn)} ids, which doesn't fit this net's {meta['n_actions']} actions")
    rng = np.random.default_rng(a.seed)
    where = {n: i for i, n in enumerate(sn)}
    known = np.array([i == 0 or (n in where and (n in BASICS or not a.forget)) for i, n in enumerate(tn)])
    # W[i, j]: how much source id j describes target id i.
    W = np.zeros((len(tn), len(sn)), dtype=np.float32)
    for i, n in enumerate(tn):
        if known[i]:
            W[i, where[n]] = 1
    new = np.flatnonzero(~known)
    cards = np.array([j for j, n in enumerate(sn) if j and n not in BASICS])
    if a.fill == "mean":
        W[np.ix_(new, cards)] = 1 / len(cards)
    elif a.fill == "random":
        W[new, rng.choice(cards, len(new))] = 1
    elif a.fill == "near" and len(new):
        ban = np.array([[tn[i] == sn[j] for j in cards] for i in new])
        W[np.ix_(new, cards)] = nearest(tt[new], st[cards], a.k, a.temp, ban)

    out = dict(sd)
    def move(x, head, per):
        body = x[head:].reshape(len(sn), -1)
        with np.errstate(all="ignore"):
            y = (W @ body).reshape(len(tn) * per, *x.shape[1:])
        return np.concatenate([x[:head], y]).astype(np.float32)
    out["policy.weight"] = move(sd["policy.weight"], off, kinds)
    out["policy.bias"] = move(sd["policy.bias"], off, kinds)
    if "sparse.weight" in sd:
        out["sparse.weight"] = move(sd["sparse.weight"], 0, zones)
    if a.text != "on":
        if "ent1.weight" not in sd:
            sys.exit("--text: this net has no text encoder")
        with np.errstate(all="ignore"):
            enc = np.maximum(st @ sd["ent1.weight"].T + sd["ent1.bias"], 0)
        for m in ("ent_out", "ent_act"):
            with np.errstate(all="ignore"):
                mean = (enc[cards] @ sd[m + ".weight"].T + sd[m + ".bias"]).mean(0)
            out[m + ".weight"] = np.zeros_like(sd[m + ".weight"])
            out[m + ".bias"] = mean.astype(np.float32)
    if a.no_score:
        w = sd["act1.weight"].copy()
        out["act1.bias"] = sd["act1.bias"] + w[:, SCORE] * SCORE_MEAN
        w[:, SCORE] = 0
        out["act1.weight"] = w
    m2 = {**meta, "game": f"{layer}:{a.to}", "n_actions": str(off + kinds * len(tn)), "n_sparse": str(zones * len(tn)),
          "note": f"{meta.get('note', '')}; carried {old} -> {a.to} (fill {a.fill}, text {a.text}{', forget' if a.forget else ''}{', no score' if a.no_score else ''})"}
    facts = {"cards": len(tn) - 1, "shared": int(known.sum()) - 1, "new": len(new)}
    return out, m2, facts


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--net", required=True)
    ap.add_argument("--to", required=True, help="format, e.g. set:DSK or cube:NAME:LIST")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--fill", choices=("zero", "mean", "near", "random"), default="mean")
    ap.add_argument("--forget", action="store_true")
    ap.add_argument("--text", choices=("on", "mean"), default="on")
    ap.add_argument("--no-score", action="store_true")
    ap.add_argument("--k", type=int, default=8)
    ap.add_argument("--temp", type=float, default=0.1)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--cache")
    ap.add_argument("--names-bin", default=str(REPO / "mtg/target.nosync/release/mtg-17l"))
    ap.add_argument("--table-bin", default=str(REPO / "mtg/data.nosync/heur-lab/bin/mtg-play7"))
    a = ap.parse_args()
    with safe_open(a.net, "np") as f:
        meta, sd = f.metadata(), {k: f.get_tensor(k) for k in f.keys()}
    old = meta["game"].partition(":")[2]
    out, m2, facts = carry(sd, meta, card_list(old, a), card_list(a.to, a), a)
    a.out.parent.mkdir(parents=True, exist_ok=True)
    tmp = a.out.with_name(a.out.name + ".tmp")
    save_file({k: np.ascontiguousarray(v) for k, v in out.items()}, tmp, metadata=m2)
    os.replace(tmp, a.out)
    print(json.dumps({"out": str(a.out), "from": old, "to": a.to, "fill": a.fill, **facts}))


if __name__ == "__main__":
    main()
