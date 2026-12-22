#!/usr/bin/env python3
"""A start for training with combat declared one creature at a time (mode 1,
mtg/ai/src/combat.rs), made from a net trained on phase's short list.

usage: python3.12 mtg/tools/combat_start.py BIN STATE.pt GAMES_DIR OUT.pt [OUT.safetensors]

The new inputs start with zero weights, so the net's judgement carries over.
One thing changes its meaning: action id (card, 6) named the blocker and now
names the attacker that is blocked. So every such row of the policy becomes the
average of the old ones, weighted by how often GAMES_DIR (a `collect` directory
of the old net) offered them: "block" keeps its overall level and says nothing
about the card yet.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
import torch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "selfplay/train"))
from model import Net, check_game, export  # noqa: E402

N_POS, N_SEM, BLOCK = 64, 8, 6  # mtg/ai/src/play.rs


def main():
    binary, state, games, out = sys.argv[1], sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4])
    spec = json.loads(subprocess.run([binary, "spec"], capture_output=True, text=True, check=True).stdout)
    check_game(state, spec["game"])
    st = torch.load(state, weights_only=False, map_location="cpu")
    count = np.zeros(spec["n_actions"])
    for f in sorted(games.glob("s*/legal.u16")):
        count += np.bincount(np.fromfile(f, dtype=np.uint16), minlength=len(count))
    rows = np.arange(N_POS + BLOCK, spec["n_actions"], N_SEM)
    w = torch.from_numpy(count[rows] / count[rows].sum()).float()
    for k in ("policy.weight", "policy.bias"):
        t = st["model"][k]
        mean = (t[rows] * (w[:, None] if t.dim() == 2 else w)).sum(0)
        t[rows] = mean
    arch = {**st["arch"], "mode": 1}
    net = Net(spec, **arch)
    net.load_state_dict(st["model"])
    tmp = out.with_name(out.name + ".tmp")
    torch.save({"model": net.state_dict(), "game": spec["game"], "arch": arch, "from": {"state": state, "blockers seen": int(count[rows].sum())}}, tmp)
    os.replace(tmp, out)
    if len(sys.argv) > 5:
        export(net, Path(sys.argv[5]), f"start for stepwise combat, from {state}")
    print(json.dumps({"out": str(out), "block rows": len(rows), "offered": int(count[rows].sum()), "distinct": int((count[rows] > 0).sum())}))


if __name__ == "__main__":
    main()
