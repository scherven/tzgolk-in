# Copied verbatim from mtg/data.nosync/lab/ppo-noise/make_dir.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Turn the whole Adam-space gradients of ppo_noise.py grads (--full) into
'updates' for ppo_steps.py scan / mix: 60 Adam steps at 3e-4 along each
chunk's mean gradient. usage: make_dir.py GRADS-DIR VARIANT OUT-DIR"""
import json, sys
from pathlib import Path
import numpy as np
src, v, out = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)
for f in sorted(src.glob("c[0-9][0-9][0-9].npz")):
    x = np.nan_to_num(np.load(f)["full_" + v].astype(np.float32)) * 3e-4 * 60
    np.save(out / f"u{f.stem[1:]}.npy", x.astype(np.float16))
(out / "config.json").write_text(json.dumps({"per": 1, "note": f"60 Adam steps at 3e-4 along each chunk's mean {v} gradient, taken as one straight step", "src": str(src)}))
print(out, "written")
