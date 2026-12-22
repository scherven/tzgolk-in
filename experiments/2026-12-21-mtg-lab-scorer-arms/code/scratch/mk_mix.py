"""Bank for the head-to-head: the final drafter's 1,152 decks, then 1,152 decks of the cycle-0 drafter (cycle-1 labels)."""
import json, numpy as np
from pathlib import Path
D = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/bridge2-scorer")
z = dict(np.load(D / "labels.npz")); nm = [str(x) for x in z["names"]]; k = np.flatnonzero((z["src"] == 2) & (z["who"] == 3)); k = np.sort(np.random.default_rng(5).choice(k, 1152, replace=False))
deep = (D / "deep/decks.jsonl").read_text().splitlines(); assert len(deep) == 1152
old = [json.dumps({"deck": [nm[j] for j in np.repeat(np.arange(len(nm)), z["deck"][i])]}) for i in k]
(D / "deep/mix.jsonl").write_text("\n".join(deep + old) + "\n"); np.save(D / "deep/mix-c01-rows.npy", k); print(len(deep), len(old), len(json.loads(old[0])["deck"]))
