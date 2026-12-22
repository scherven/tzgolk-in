"""Block rows made before the scores were saved: take them off the list so that the next step makes them again (same seeds)."""
import json, shutil
from pathlib import Path
import numpy as np
D = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/combat')
rows = [json.loads(x) for x in (D / "fit.jsonl").read_text().splitlines()]
keep, drop = [], []
for r in rows:
    f = D / "q" / f"{r['name']}.npz"
    (keep if r["games"] != 18000 or "q" in np.load(f).files else drop).append(r)
shutil.copy(D / "fit.jsonl", D / "fit-before-redo.jsonl")
(D / "fit.jsonl").write_text("".join(json.dumps(r) + "\n" for r in keep))
print(len(rows), "rows,", len(keep), "kept,", len(drop), "to make again:", sorted({r["kind"] + r["inputs"] for r in drop}))
