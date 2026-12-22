#!/usr/bin/env python3
"""Judge a drafter without playing a game: let it draft against an older one,
build the decks, and ask deck scorers who would win.

usage: python3.12 mtg/tools/scorer_judge.py --new NET --old NET --decks OUT.jsonl
           --scorer JUDGE.json [--scorer REWARD.json ...] [--build MODEL.json]
           [--deals 100] [--threads 2] [--seed 4242] [--draft-bin mtg-draft]

NEW and OLD are draft nets (.safetensors) or arena specs (bot:heuristic). NEW
takes 1 seat of 8 and OLD the other 7, once per seat, so 100 deals give 800
drafts by NEW. --build is the scorer that builds the decks of both (default:
the first --scorer). OUT.jsonl keeps the decks and is reused if it exists.
Prints per scorer the win rate it predicts for NEW's decks against OLD's from
the same pods, with a 95% interval over deals.

Use a judge that shares no games with the reward NEW was trained on: a drafter
exploits the luck in its own reward, so that reward always promises too much.
scorer_free.py --half 0 and --half 1 give such a pair for nothing.
Checked on the eight later gates of the bridge run (2026-12-21,
mtg/research/bridge2/02-scorer.md): a judge fitted on the play layer's
training games fitted them within their own noise as a set (chi-square 9.9 on
8, worst miss 2.4 standard errors) and called both rejections (0.486 / 0.456,
real games 0.477 / 0.459). The reward itself had promised 0.527 for the last
one.

It takes about 45 s on 2 threads. Ctrl-C loses nothing but the unfinished draft.
"""
import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

os.environ.setdefault("VECLIB_MAXIMUM_THREADS", "2")
import numpy as np

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "mtg/tools"))
from scorer_free import weights_of  # noqa: E402
from scorer_gen import full  # noqa: E402
from scorer_models import BASICS, base_features, sigmoid  # noqa: E402

HUMAN = REPO / "mtg/data.nosync/human"
EXE = ".exe" if os.name == "nt" else ""


def draft(a, cards):
    """One line per seat: {"new", "deal", "seat", "deck"}."""
    spec = lambda x: x if ":" in x and not Path(x).exists() else f"net:{x}"
    env = dict(os.environ, MTG_DECK_MODEL=str(a.build or a.scorer[0]))
    env.setdefault("MTG_FORMAT", "set:FDN")
    env.setdefault("MTG_HUMAN_DECKS", str(HUMAN / "fdn-decks.jsonl"))
    env.setdefault("MTG_HUMAN_POOLS", str(HUMAN / "fdn-pools.jsonl"))
    log = a.decks.with_suffix(".tmp.bin.zst")
    log.unlink(missing_ok=True)
    try:
        for cmd in ([a.draft_bin, "arena", "--a", spec(a.new), "--b", spec(a.old), "--deals", str(a.deals), "--players", "8",
                     "--threads", str(a.threads), "--seed", str(a.seed), "--quiet", "--log", str(log)],
                    [a.draft_bin, "stats", "--log", str(log), "--threads", str(a.threads)]):
            r = subprocess.run(cmd, env=env, capture_output=True, text=True)
            if r.returncode:
                sys.exit(r.stderr)
        rows = []
        for line in r.stdout.splitlines():
            j = json.loads(line)
            for s, seat in enumerate(j["game"]["seats"]):
                rows.append({"new": int(j["policies"][s] == 0), "deal": j["deal"], "seat": s, "deck": full(seat["deck"], cards)})
    finally:
        log.unlink(missing_ok=True)
    tmp = a.decks.with_suffix(".tmp")
    tmp.write_text("".join(json.dumps(x) + "\n" for x in rows))
    tmp.replace(a.decks)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--new")
    ap.add_argument("--old")
    ap.add_argument("--decks", type=Path, required=True)
    ap.add_argument("--scorer", type=Path, action="append", required=True)
    ap.add_argument("--build", type=Path)
    ap.add_argument("--deals", type=int, default=100)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--seed", type=int, default=4242)
    ap.add_argument("--draft-bin", default=str(REPO / f"mtg/target.nosync/release/mtg-draft{EXE}"))
    a = ap.parse_args()
    cards = json.loads((HUMAN / "fdn-cards.json").read_text())
    if not a.decks.exists():
        if not (a.new and a.old):
            sys.exit(f"{a.decks} does not exist: give --new and --old to draft it")
        draft(a, cards)
    rows = [json.loads(line) for line in open(a.decks)]
    names = sorted(c for c in cards if c not in BASICS) + list(BASICS)
    col = {c: i for i, c in enumerate(names)}
    M = np.zeros((len(rows), len(names)), np.uint8)
    for r, q in enumerate(rows):
        for c in q["deck"]:
            M[r, col[c]] += 1
    new = np.array([q.get("new", q.get("arm")) for q in rows]) == 1
    deals, inv = np.unique(np.array([q["deal"] for q in rows]), return_inverse=True)
    X = base_features(M, names).astype(np.float32)
    print(f"{new.sum()} decks by the new drafter, {(~new).sum()} by the old one, {len(deals)} sets of packs")
    for f in a.scorer:
        s = X @ weights_of(json.loads(f.read_text()), names).astype(np.float32)
        old = s[~new][::max(1, (~new).sum() // 1500)]
        p = np.array([sigmoid(x - old).mean() for x in s[new]])
        d = inv[new]
        m = np.bincount(d, p, minlength=len(deals)) / np.maximum(np.bincount(d, minlength=len(deals)), 1)
        print(f"{f.name:28s} new drafter wins {p.mean():.3f} +-{1.96 * m.std(ddof=1) / len(m) ** 0.5:.3f}")


if __name__ == "__main__":
    main()
