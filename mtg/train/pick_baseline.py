#!/usr/bin/env python3
"""Reference numbers for pick pretraining: a card-ranking baseline fit on the
train split of an `mtg-17l` import, scored on the held-out split.

  python3 mtg/train/pick_baseline.py --data mtg/data.nosync/human/fdn-premier

Baseline: each card's pick rate (times taken / times seen in a pack, train
split); the prediction is the legal card with the highest rate. Ignores the
pool, so it measures how much "just take the best card" explains.
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np




def light(d: Path, spec: dict):
    """Only the arrays this needs (skips the large sparse ids)."""
    act = np.fromfile(d / "act.u16", np.uint16).astype(np.int64)
    nl = np.fromfile(d / "nlegal.u16", np.uint16).astype(np.int64)
    legal = np.fromfile(d / "legal.u16", np.uint16).astype(np.int64)
    obs = np.fromfile(d / "obs.u8", np.uint8).reshape(-1, spec["d_obs"])
    skill = np.fromfile(d / "skill.u8", np.uint8)
    off = np.concatenate([[0], np.cumsum(nl)])
    return act, nl, legal, off, obs, skill


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", type=Path, required=True)
    a = ap.parse_args()
    spec = json.loads((a.data / "spec.json").read_text())
    V = spec["n_actions"]
    seen, taken = np.zeros(V), np.zeros(V)
    for d in sorted((a.data / "train").glob("s[0-9]*")):
        act, nl, legal, off, _, _ = light(d, spec)
        np.add.at(seen, legal, 1)
        np.add.at(taken, legal[off[:-1] + act], 1)
    rate = taken / np.maximum(seen, 1)
    res = {}
    for d in sorted((a.data / "test").glob("s[0-9]*")):
        act, nl, legal, off, obs, skill = light(d, spec)
        score = rate[legal]
        row = np.repeat(np.arange(len(nl)), nl)
        best = np.full(len(nl), -1.0)
        np.maximum.at(best, row, score)
        # first legal index reaching the row's best score
        is_best = score >= best[row]
        first = np.full(len(nl), -1)
        idx = np.arange(len(legal)) - off[row]
        cand = np.where(is_best, idx, 10**9)
        first = np.minimum.reduceat(cand, off[:-1]) if len(nl) else first
        hit = first == act
        groups = {"all": np.ones(len(nl), bool), "top": (skill >= 58) & (skill != 255)}
        for p in range(3):
            groups[f"pack{p + 1}"] = obs[:, 0] == p
        for lo, hi in ((0, 1), (1, 5), (5, 9), (9, 15)):
            groups[f"pick{lo + 1}-{hi}"] = (obs[:, 1] >= lo) & (obs[:, 1] < hi)
        for k, m in groups.items():
            s = res.setdefault(k, [0, 0])
            s[0] += int(hit[m].sum())
            s[1] += int(m.sum())
    print(json.dumps({k: {"top1": round(h / max(n, 1), 4), "n": n} for k, (h, n) in res.items()}))


if __name__ == "__main__":
    main()
