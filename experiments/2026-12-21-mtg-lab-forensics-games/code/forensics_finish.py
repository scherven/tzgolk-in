#!/usr/bin/env python3
# Copied verbatim from mtg/tools/forensics_finish.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Results of the last queued tests of mtg/research/bridge2/01-forensics.md,
each held against the rule that was set before it ran.

usage: python3.12 mtg/tools/forensics_finish.py

Reads what the cpu lane of lab_queue.py has finished; nothing is played here.
- 2x2 (step forensics-pod-fd-start, written by pod_cell.py): win rate of one
  seat against seven heuristic seats in the same rooms, for heuristic or final
  draft x start or final play net; the interaction in win rate and in logits,
  bootstrap over rooms. Works on the rooms finished so far.
- builder (forensics-builders): the scorer's greedy build against the room's
  heuristic build of the same final-drafter pools.
- edge (forensics-edge-decks0, -drafted): the final play net against the start
  net on the pre-run decks and on drafted decks.
- length (forensics-length): turns, attackers and blockers per game over the
  play run, from one logged game per iteration.
"""
import json
from pathlib import Path

import numpy as np

D = Path(__file__).resolve().parents[1] / "data.nosync"
F, Q = D / "bridge/forensics", D / "lab/queue/cpu"
rng = np.random.default_rng(0)
lg = lambda p: np.log(p / (1 - p))


def rows(p):
    for line in open(p):
        if line.startswith("{"):
            try:
                yield json.loads(line)
            except ValueError:          # the line being written
                pass


def cell(p):
    w = {}
    for r in rows(p):
        g = [x for m in r["matches"] for x in m["games"] if 0 in x["seats"] and x.get("winner") is not None]
        w[r["room"]] = (sum(x["winner"] == 0 for x in g), len(g), r["seed"])
    return w


def twobytwo():
    p = F / "pod-fd-start.jsonl"
    if not p.exists():
        return print("2x2: not run yet")
    P = [cell(x) for x in (D / "bridge/final/pod-gae08.jsonl", D / "bridge/final/pod-final-hd.jsonl", p, D / "bridge/final/pod-joint.jsonl")]
    R = sorted(set.intersection(*map(set, P)))
    assert all(len({v[r][2] for v in P}) == 1 for r in R), "the arms have different seeds"
    A = np.array([[v[r][:2] for r in R] for v in P], float)

    def st(ix):
        s = A[:, ix].sum(1)
        hs, he, ds, de = s[:, 0] / s[:, 1]
        return [hs, he, ds, de, he - hs, de - ds, ds - hs, de - he, de - ds - he + hs, lg(de) - lg(ds) - lg(he) + lg(hs)]
    n = len(R)
    s = st(np.arange(n))
    lo, hi = np.percentile([st(rng.integers(0, n, n)) for _ in range(4000)], [2.5, 97.5], 0)
    print(f"2x2 on {n} of 1000 rooms (rule: an interaction counts only if it excludes 0 on both scales)")
    for t, a, b, c in zip(("heuristic draft, start play", "heuristic draft, final play", "final drafter, start play", "final drafter, final play",
                           "play gain, heuristic draft", "play gain, final drafter", "draft gain, start play", "draft gain, final play",
                           "interaction, win rate", "interaction, logits"), s, lo, hi):
        print(f"  {t:30s} {a:+.3f} [{b:+.3f}, {c:+.3f}]")


def builder():
    p = F / "builders-results.jsonl"
    if not (Q / "046-forensics-builders.done").exists() or not p.exists():
        return print("builder: not run yet")
    n = sum(1 for _ in open(F / "decks-builders.jsonl"))
    by = {}
    for r in rows(p):                   # even decks: heuristic build, odd: greedy; scores[0] is deck x's
        x = r["deal"] % n
        y = (x + 1 + (r["deal"] // n) % (n - 1)) % n
        if (x + y) % 2 and r["scores"][0] != r["scores"][1]:
            by.setdefault(r["deal"], []).append(float((r["scores"][0] > r["scores"][1]) == (x % 2 == 1)))
    d = np.array([np.mean(v) for v in by.values()])
    ci = np.percentile([rng.choice(d, len(d)).mean() for _ in range(4000)], [2.5, 97.5])
    print(f"builder: greedy build wins {d.mean():.3f} [{ci[0]:.3f}, {ci[1]:.3f}], {len(d)} deals (rule: 0.52+ and above 0.50: use it everywhere)")


def edge():
    v = {}
    for k in ("decks0", "drafted"):
        p = Q / f"050-forensics-edge-{k}"
        if not p.with_suffix(".done").exists():
            return print("edge: not run yet")
        v[k] = list(rows(p.with_suffix(".log")))[-1]
        print(f"edge of the final over the start play net, {k}: {v[k]['win']:.3f} +-{v[k]['win_ci95']:.3f}")
    d, e = v["decks0"]["win"] - v["drafted"]["win"], np.hypot(v["decks0"]["win_ci95"], v["drafted"]["win_ci95"])
    print(f"  larger on pre-run decks by {100 * d:+.1f} +-{100 * e:.1f} points (rule: 3+ points: the broken deck feed cost strength)")


def length():
    p = Q / "050-forensics-length"
    if not p.with_suffix(".done").exists():
        return print("length: not run yet")
    R = np.array([[x["i"], x["game"]["turns"], sum(x["game"]["attackers"]), sum(x["game"]["blockers"])]
                  for x in rows(p.with_suffix(".log")) if x.get("game") and not any(x["policies"]) and x["game"].get("winner") is not None], float)
    print("length: turns per game, attackers and blockers per turn")
    for lo, hi in ((0, 400), (400, 1000), (1000, 1500), (1500, 1966)):
        r = R[(R[:, 0] >= lo) & (R[:, 0] < hi)]
        t = r[:, 1]
        q = lambda j: (lambda m: f"{m:.2f} +-{1.96 * np.sqrt(((r[:, j] - m * t) ** 2).sum()) / t.sum():.2f}")(r[:, j].sum() / t.sum())
        print(f"  iterations {lo:4d}-{hi:4d}: {t.mean():.1f} +-{1.96 * t.std() / len(t) ** .5:.1f}  {q(2)}  {q(3)}  ({len(r)} games)")


if __name__ == "__main__":
    twobytwo()
    builder()
    edge()
    length()
