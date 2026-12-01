#!/usr/bin/env python3
"""Export a trained model (final.pt) to the safetensors file `src/nn.rs` loads.

    export.py WORKDIR/final.pt OUT.safetensors [--note TEXT]

Writes to OUT.tmp and renames, so OUT is never a partial file. The metadata
carries the encoder geometry; the Rust loader refuses a file whose geometry
does not match the build.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

import torch
from safetensors.torch import save_file

sys.path.insert(0, str(Path(__file__).resolve().parent))
from model import WingspanNet  # noqa: E402


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("final")
    ap.add_argument("out")
    ap.add_argument("--note", default="")
    a = ap.parse_args()
    st = torch.load(a.final, weights_only=False)
    schema = st["schema"]
    model = WingspanNet(schema, **st["arch"])
    model.load_state_dict(st["model"])
    sd = {k: v.detach().float().contiguous().clone() for k, v in model.state_dict().items()}
    # Drop the padding row of the card table.
    sd["stem_cards.weight"] = sd["stem_cards.weight"][: model.n_card_rows].contiguous()
    enc = schema["encoder"]
    meta = {
        "format": "wingspan-net",
        "encoder_version": str(enc["encoder_version"]),
        "d_dense": str(enc["d_dense"]),
        "n_card_rows": str(enc["n_card_rows"]),
        "n_actions": str(enc["n_actions"]),
        "width": str(model.width),
        "blocks": str(model.n_blocks),
        "head": str(model.head),
        "train_steps": str(st.get("step", 0)),
        "note": a.note,
    }
    out = Path(a.out)
    tmp = out.with_name(out.name + ".tmp")
    save_file(sd, str(tmp), metadata=meta)
    with open(tmp, "rb") as f:
        os.fsync(f.fileno())
    os.replace(tmp, out)
    print(f"export: {out} ({sum(v.numel() for v in sd.values())/1e6:.2f}M params)")


if __name__ == "__main__":
    main()
