#!/usr/bin/env python3.12
"""Decks of three drafters from the same packs and seats, and what games between them say.

  draft_ab.py decks --dir DIR --f NET --l NET     (minutes; a finished draft is kept)
      Every drafter takes each seat of the same 100 pods once, with the start drafter i03080 in the other
      seats: 800 decks per arm that differ only in the drafter. Writes DIR/arms.jsonl (one deck per line,
      arm after arm) and DIR/arms.json, and prints what each scorer expects, before any game.
        base  i03080's picks, built by the last refit of the bridge run (s-current.json)
        L     picks of the drafter trained on that same scorer, built by it
        F     picks of the drafter trained on half 0 of the free games, built by that half's scorer
        B     base's picks, built by the scorer of half 0 (what the builder alone does)
  draft_ab.py games --dir DIR --games 40000 --threads 8
      One game per deal between two random decks of arms.jsonl, the final play net's likeliest move on
      both sides. Goes on where it was stopped.
  draft_ab.py rates --dir DIR
      Differences between arms in points of win rate, with 95% intervals (clustered by pack set on both sides).
"""
import argparse
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

os.environ.setdefault("VECLIB_MAXIMUM_THREADS", "2")
import numpy as np

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "mtg/tools"))
from greedy_build import Builder  # noqa: E402
from scorer_free import weights_of  # noqa: E402
from scorer_gen import full  # noqa: E402
from scorer_models import BASICS, base_features, sigmoid  # noqa: E402

DATA = REPO / "mtg/data.nosync"
LAB = DATA / "lab/bridge2-scorer"
BASE = DATA / "runs/bridge-draft/nets/i03080.safetensors"
REFIT, HALF0, HALF1 = DATA / "bridge/s-current.json", LAB / "s-free-half0.json", LAB / "s-free-half1.json"
ARMS = ("base", "L", "F", "B")
ENV = {"MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": str(DATA / "human/fdn-decks.jsonl"),
       "MTG_HUMAN_POOLS": str(DATA / "human/fdn-pools.jsonl"), "MTG_DECK_MODEL": str(REFIT)}


def drafts(net, out, a):
    """{(deal, seat): picks} of `net` in every seat of `a.deals` pods, i03080 in the other seats."""
    if not out.exists():
        log = out.with_suffix(".tmp.bin.zst")
        log.unlink(missing_ok=True)
        env = {**os.environ, **ENV}
        rows = []
        for cmd in ([a.draft_bin, "arena", "--a", f"net:{net}", "--b", f"net:{BASE}", "--deals", str(a.deals), "--players", "8",
                     "--threads", str(max(1, a.threads // 3)), "--seed", str(a.seed), "--quiet", "--log", str(log)],
                    [a.draft_bin, "stats", "--log", str(log), "--threads", str(max(1, a.threads // 3))]):
            r = subprocess.run(cmd, env=env, capture_output=True, text=True)
            if r.returncode:
                sys.exit(r.stderr)
        for line in r.stdout.splitlines():
            j = json.loads(line)
            s = j["policies"].index(0)
            rows.append({"deal": j["deal"], "seat": s, "picks": j["game"]["seats"][s]["picks"]})
        log.unlink(missing_ok=True)
        tmp = out.with_suffix(".tmp")
        tmp.write_text("".join(json.dumps(x) + "\n" for x in rows))
        tmp.replace(out)
    return {(q["deal"], q["seat"]): q["picks"] for q in map(json.loads, open(out))}


def table(decks, names):
    col = {c: i for i, c in enumerate(names)}
    M = np.zeros((len(decks), len(names)), np.uint8)
    for r, deck in enumerate(decks):
        for c in deck:
            M[r, col[c]] += 1
    return M


def cmd_decks(a):
    cards = json.loads((DATA / "human/fdn-cards.json").read_text())
    names = sorted(c for c in cards if c not in BASICS) + list(BASICS)
    a.dir.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(3) as pool:
        jobs = {arm: pool.submit(drafts, net, a.dir / f"picks-{arm}.jsonl", a) for arm, net in (("base", BASE), ("L", a.l), ("F", a.f))}
        picks = {arm: j.result() for arm, j in jobs.items()}
    picks["B"] = picks["base"]
    keys = sorted(picks["base"])
    assert all(sorted(p) == keys for p in picks.values()), "the arms saw different packs"
    first = lambda arm: [picks[arm][k][0] for k in keys]
    print(f"{len(keys)} drafts per arm; the first pick is base's in {np.mean([x == y for x, y in zip(first('L'), first('base'))]):.0%} of L's "
          f"drafts and {np.mean([x == y for x, y in zip(first('F'), first('base'))]):.0%} of F's")
    build = {"base": Builder(REFIT), "L": Builder(REFIT), "F": Builder(HALF0), "B": Builder(HALF0)}
    decks = [full(build[arm].build(picks[arm][k])[1], cards) for arm in ARMS for k in keys]
    assert all(len(d) == 40 for d in decks)
    (a.dir / "arms.jsonl").write_text("".join(json.dumps({"deck": d}) + "\n" for d in decks))
    (a.dir / "arms.json").write_text(json.dumps({"arms": ARMS, "keys": keys, "f": str(a.f), "l": str(a.l), "seed": a.seed}))
    X, n = base_features(table(decks, names), names).astype(np.float32), len(keys)
    deal = np.unique(np.array([k[0] for k in keys]), return_inverse=True)[1]
    print("points of win rate over base, as each scorer expects them")
    for f, what in ((HALF1, "judge: free games, half 1"), (HALF0, "F's own reward: half 0"), (REFIT, "L's own reward: last refit")):
        s = X @ weights_of(json.loads(f.read_text()), names).astype(np.float32)
        p = np.array([sigmoid(x - s[:n]).mean() for x in s]).reshape(len(ARMS), n)
        line = []
        for i, arm in enumerate(ARMS[1:], 1):
            m = np.bincount(deal, p[i] - p[0]) / np.bincount(deal)
            line.append(f"{arm} {100 * m.mean():+.2f} +-{196 * m.std(ddof=1) / len(m) ** 0.5:.2f}")
        print(f"  {what:28s} " + "   ".join(line))


def cmd_games(a):
    net = f"net:{DATA / 'runs/bridge-play/nets/i01960.safetensors'}"
    env = {**os.environ, "MTG_FORMAT": "set:FDN", "MTG_HUMAN_DECKS": str(a.dir / "arms.jsonl"),
           "MTG_PHASE": str(DATA / "lab/phase-data-1216")}
    sys.exit(subprocess.run(["nice", "-n", "10", str(DATA / "lab/bin/mtg-play13"), "arena", "--a", net, "--b", net, "--deals", str(a.games), "--players", "2",
                             "--threads", str(a.threads), "--seed", "9500", "--once", "--quiet", "--resume", "--results", str(a.dir / "games.jsonl")], env=env).returncode)


def pair_of(deal, n):
    """The two decks of a deal (mtg/ai/src/play.rs)."""
    a = (deal % np.uint64(n)).astype(np.int64)
    b = ((a.astype(np.uint64) + np.uint64(1) + (deal // np.uint64(n)) % np.uint64(n - 1)) % np.uint64(n)).astype(np.int64)
    return a, b


def cmd_rates(a):
    """y = 1/2 + first-seat edge + strength[arm of deck 0] - strength[arm of deck 1]; errors clustered by pack set on both sides."""
    info = json.loads((a.dir / "arms.json").read_text())
    n, K = len(info["keys"]), len(ARMS)
    rows = []
    for line in open(a.dir / "games.jsonl"):
        try:
            rows.append(json.loads(line))
        except ValueError:
            pass  # a line cut off by a stop
    deal = np.array([r["deal"] for r in rows], np.uint64)
    score = np.array([r["scores"][0] for r in rows], float)
    print(f"{len(rows)} games, {(score == 0).sum()} draws")
    x, y = pair_of(deal, n * K)
    keep = score != 0
    x, y, won = x[keep], y[keep], (score[keep] > 0).astype(float)
    packs = np.array([k[0] for k in info["keys"]] * K, np.uint64)
    D = np.zeros((len(x), K))
    r = np.arange(len(x))
    np.add.at(D, (r, x // n), 1)
    np.add.at(D, (r, y // n), -1)
    D[:, 0] = 1  # base is the reference; this column is the first-seat edge
    H = np.linalg.inv(D.T @ D)
    th = H @ (D.T @ (won - 0.5))
    u = D * (won - 0.5 - D @ th)[:, None]
    uq, inv = np.unique(np.r_[packs[x], packs[y]], return_inverse=True)
    C = np.zeros((len(uq), K))
    np.add.at(C, inv, np.r_[u, u])
    same = packs[x] == packs[y]
    V = H @ (C.T @ C - u.T @ u - (u[same].T @ u[same])) @ H
    V0 = H @ (u.T @ u) @ H
    print(f"first seat {100 * th[0]:+.2f} points")
    e = {arm: np.eye(K)[i] if i else np.zeros(K) for i, arm in enumerate(ARMS)}
    for p, q, what in (("F", "base", "free games as reward, drafter and builder"), ("L", "base", "label games as reward"), ("F", "L", "free against label games"),
                       ("B", "base", "the builder alone"), ("F", "B", "F's drafter alone")):
        v = e[p] - e[q]
        se = max(v @ V @ v, v @ V0 @ v) ** 0.5
        print(f"{p:>4} - {q:<4} {100 * v @ th:+.2f} +-{196 * se:.2f} points   {what}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cmd", choices=("decks", "games", "rates"))
    ap.add_argument("--dir", type=Path, required=True)
    ap.add_argument("--f", type=Path)
    ap.add_argument("--l", type=Path)
    ap.add_argument("--deals", type=int, default=100)
    ap.add_argument("--games", type=int, default=40000)
    ap.add_argument("--threads", type=int, default=6)
    ap.add_argument("--seed", type=int, default=5151)
    ap.add_argument("--draft-bin", default=str(DATA / "runs/bridge-draft/bin/mtg-draft"))
    a = ap.parse_args()
    a.dir = a.dir.resolve()
    {"decks": cmd_decks, "games": cmd_games, "rates": cmd_rates}[a.cmd](a)


if __name__ == "__main__":
    main()
