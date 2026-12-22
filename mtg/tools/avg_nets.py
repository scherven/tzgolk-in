#!/usr/bin/env python3
"""Average the weights of several exported nets (selfplay safetensors) into one.

usage: python3.12 mtg/tools/avg_nets.py OUT.safetensors NET [NET ...]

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


def main():
    out, nets = Path(sys.argv[1]), sys.argv[2:]
    tot, meta = None, None
    for n in nets:
        with safe_open(n, "np") as f:
            meta = f.metadata()
            t = {k: f.get_tensor(k).astype(np.float64) for k in f.keys()}
        if tot is None:
            tot = t
        else:
            assert t.keys() == tot.keys(), f"{n}: other tensors"
            for k in tot:
                tot[k] += t[k]
    meta["note"] = f"average of {len(nets)} nets, {Path(nets[0]).stem}..{Path(nets[-1]).stem}"
    tmp = out.with_name(out.name + ".tmp")
    save_file({k: (v / len(nets)).astype(np.float32) for k, v in tot.items()}, str(tmp), metadata=meta)
    os.replace(tmp, out)
    print(json.dumps({"out": str(out), "nets": len(nets)}))


if __name__ == "__main__":
    main()
