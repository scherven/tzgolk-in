#!/usr/bin/env python3
"""Check that the Rust forward pass (`netcheck`) matches PyTorch on real records.

    parity.py WORKDIR/final.pt NET.safetensors REPLAY_DIR [--k 64] [--netcheck PATH]

Exits non-zero if any prior, value or score differs by more than 1e-3.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import WingspanNet  # noqa: E402
from replay import load_schema  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("final")
    ap.add_argument("net")
    ap.add_argument("replay")
    ap.add_argument("--k", type=int, default=64)
    ap.add_argument("--netcheck", default=str(ROOT / "target" / "release" / "netcheck"))
    a = ap.parse_args()
    out = subprocess.run([a.netcheck, a.net, a.replay, str(a.k)], capture_output=True, text=True, check=True)
    rust = [json.loads(l) for l in out.stdout.splitlines() if l.strip()]

    schema = load_schema(Path(a.replay))
    st = torch.load(a.final, weights_only=False)
    model = WingspanNet(st["schema"], **st["arch"])
    model.load_state_dict(st["model"])
    model.eval()
    rs = schema["record_size"]
    enc = schema["encoder"]
    rows = []
    for p in sorted(Path(a.replay).glob("*.wsr")):
        n = p.stat().st_size // rs
        rows.append(np.fromfile(p, dtype=np.uint8).reshape(n, rs))
    r = np.concatenate(rows)[: len(rust)]
    cards = r[:, schema["off_cards"]:schema["off_cards"] + 2 * enc["card_cap"]].copy().view("<u2").astype(np.int64)
    cards[cards == enc["card_pad"]] = enc["n_card_rows"]
    dense = torch.from_numpy(r[:, schema["off_dense"]:schema["off_dense"] + enc["d_dense"]].copy())
    with torch.no_grad():
        logits, vlog, spred = model(dense, torch.from_numpy(cards))
    worst = 0.0
    for i, rr in enumerate(rust):
        npl = int(r[i, 20])
        npol = int(r[i, 24:26].view("<u2")[0])
        ids = r[i, schema["off_pol_id"]:schema["off_pol_id"] + 2 * npol].copy().view("<u2").astype(np.int64)
        pri = torch.softmax(logits[i, ids], 0).numpy()
        val = torch.softmax(vlog[i, :npl], 0).numpy()
        sc = spred[i, :npl].numpy() * 100
        worst = max(worst,
                    float(np.abs(pri - np.array(rr["priors"])).max()),
                    float(np.abs(val - np.array(rr["value"][:npl])).max()),
                    float(np.abs(sc - np.array(rr["score"][:npl])).max()) / 100)
    print(f"parity: {len(rust)} records, max abs difference {worst:.2e}")
    sys.exit(0 if worst < 1e-3 else 1)


if __name__ == "__main__":
    main()
