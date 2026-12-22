#!/usr/bin/env python3
"""Average the weights of several exported nets (selfplay safetensors) into one.

usage: python3.12 mtg/tools/avg_nets.py OUT.safetensors NET [NET ...]
       python3.12 mtg/tools/avg_nets.py --state STATE.pt OUT.pt NET.safetensors

The second form makes a start for ppo.py --init: STATE.pt's weights (its
critic and other training-only heads) with NET's play-time weights.

Averaging the checkpoints of a run that has stopped improving removes the
noise its last updates left in the weights (stochastic weight averaging).
All nets must have the same shapes and game; the metadata is the last one's.
"""
import json
import os
import sys
from pathlib import Path

import numpy as np
from safetensors import safe_open
from safetensors.numpy import save_file


def make_state(state: str, out: Path, net: str):
    import torch
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "selfplay/train"))
    from model import check_game, game_of
    game = game_of(net)
    check_game(state, game, game)  # the shapes below tell when an old state doesn't name its game
    st = torch.load(state, weights_only=False, map_location="cpu")
    with safe_open(net, "pt") as f:
        new = {k: f.get_tensor(k) for k in f.keys()}
    for k, v in new.items():
        assert st["model"][k].shape == v.shape, f"{k}: {tuple(v.shape)} against {tuple(st['model'][k].shape)}"
        st["model"][k] = v
    tmp = out.with_name(out.name + ".tmp")
    torch.save({"model": st["model"], "game": game, "arch": st["arch"], "from": {"state": state, "net": net}}, tmp)
    os.replace(tmp, out)
    print(json.dumps({"out": str(out), "from_net": len(new), "from_state": sorted(set(st["model"]) - set(new))}))


def main():
    if sys.argv[1] == "--state":
        return make_state(sys.argv[2], Path(sys.argv[3]), sys.argv[4])
    out, nets = Path(sys.argv[1]), sys.argv[2:]
    tot, meta = None, None
    for n in nets:
        with safe_open(n, "np") as f:
            meta = f.metadata()
            t = {k: f.get_tensor(k).astype(np.float64) for k in f.keys()}
        if tot is None:
            tot, game = t, meta["game"]
        else:
            assert t.keys() == tot.keys(), f"{n}: other tensors"
            assert meta["game"] == game, f"{n}: a net for {meta['game']}, the first is for {game}"
            for k in tot:
                tot[k] += t[k]
    meta["note"] = f"average of {len(nets)} nets, {Path(nets[0]).stem}..{Path(nets[-1]).stem}"
    tmp = out.with_name(out.name + ".tmp")
    save_file({k: (v / len(nets)).astype(np.float32) for k, v in tot.items()}, str(tmp), metadata=meta)
    os.replace(tmp, out)
    print(json.dumps({"out": str(out), "nets": len(nets)}))


if __name__ == "__main__":
    main()
