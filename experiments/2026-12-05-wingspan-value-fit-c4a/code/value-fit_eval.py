# recovered verbatim from wingspan/data.nosync/experiments/value-fit/eval.py (R² evaluation); never committed; copied by the 2026-12-21 Wingspan backfill
"""Value-head fit: how well a trained net predicts the final margin, by stage.

usage: python3 eval.py MODEL.pt [MODEL.pt ...]   (run from wingspan/)
       [--test DIR] [--games N]

Test records: c4a replay g0007 (games by c4a gen 7, never trained on by any
arm). Stage = approximate round from ply / records in the game (2-player turn
counts 8, 7, 6, 5). For each stage: R^2 of the real final margin (mover minus
opponent) on the value head's margin (temp * logit of the mover's share, the
inverse of sigmoid(margin/temp)) and on the score head's margin. Compare with
the ceilings from data/experiments/c4a-diag (rounds 1-4: 0.37, 0.62, 0.98, 1.00).
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, "train")
from model import WingspanNet  # noqa: E402
from replay import Window  # noqa: E402

CEIL = [0.37, 0.62, 0.98, 1.00]
EDGES = np.array([8, 15, 21]) / 26.0  # cumulative turn share at the end of rounds 1-3


def r2(y, x):
    if len(y) < 3:
        return float("nan")
    c = np.corrcoef(x, y)[0, 1]
    return float(c * c)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("models", nargs="+")
    ap.add_argument("--test", default="data/runs/c4a/replay/g0007")
    ap.add_argument("--games", type=int, default=3000)
    ap.add_argument("--temp", type=float, default=25.0)
    ap.add_argument("--json", default=None)
    a = ap.parse_args()
    win = Window([Path(a.test)], 1 << 62)
    idx = win.game_rows(win.pick_games(a.games, holdout=None))
    out = {}
    for mp in a.models:
        st = torch.load(mp, weights_only=False, map_location="cpu")
        model = WingspanNet(st["schema"], **st["arch"])
        model.load_state_dict(st["model"] if "model" in st else st["state_dict"])
        model.eval()
        vm, sm, real, stage = [], [], [], []
        with torch.no_grad():
            for i in range(0, len(idx), 4096):
                b = win.parse(win.rows(idx[i:i + 4096]))
                _, vlog, spred = model(torch.from_numpy(b["dense"]), torch.from_numpy(b["cards"]))
                vlog, spred = vlog.numpy(), spred.numpy()
                vm.append(a.temp * (vlog[:, 0] - vlog[:, 1]))
                sm.append(spred[:, 0] - spred[:, 1])
                real.append(b["score"][:, 0] - b["score"][:, 1])
                stage.append(np.searchsorted(EDGES, b["ply"] / np.maximum(b["n_in_game"], 1), side="right"))
        vm, sm, real, stage = map(np.concatenate, (vm, sm, real, stage))
        row = {}
        for k in range(4):
            m = stage == k
            row[f"r{k + 1}"] = {"value": r2(real[m], vm[m]), "score": r2(real[m], sm[m]), "n": int(m.sum())}
        row["all"] = {"value": r2(real, vm), "score": r2(real, sm), "n": int(len(real))}
        out[mp] = row
        name = "/".join(Path(mp).parts[-2:])
        cells = "  ".join(f"r{k + 1} {row[f'r{k + 1}']['value']:.2f}/{row[f'r{k + 1}']['score']:.2f}" for k in range(4))
        print(f"{name:40s} {cells}   all {row['all']['value']:.2f}/{row['all']['score']:.2f}")
    print(f"{'ceiling (c4a-diag)':40s} " + "  ".join(f"r{k + 1} {c:.2f}     " for k, c in enumerate(CEIL)))
    print("(value-head R^2 / score-head R^2 of the real final margin)")
    if a.json:
        Path(a.json).write_text(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
