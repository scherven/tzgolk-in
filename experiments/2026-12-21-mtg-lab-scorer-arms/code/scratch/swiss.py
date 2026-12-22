import numpy as np
from pathlib import Path
F = Path("/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
for f in sorted(F.glob("pod-*.npz")):
    z = np.load(f, allow_pickle=True); a, b, y = z["a"], z["b"], z["y"]; n = len(y); pod = a // 8; print(f.name, "same pod in every game:", (pod == b // 8).all(), "games per pod", np.bincount(pod).min(), np.bincount(pod).max())
    # rounds: the order of games inside a pod
    o = np.argsort(pod, kind="stable"); w = np.zeros(len(z["X"])); played = np.zeros(len(z["X"]), int); eq = np.zeros(3); tot = np.zeros(3); rep = 0
    for k in o:
        r = played[a[k]];
        if r < 3 and played[b[k]] == r: eq[r] += w[a[k]] == w[b[k]]; tot[r] += 1
        w[a[k]] += y[k]; w[b[k]] += 1 - y[k]; played[a[k]] += 1; played[b[k]] += 1
    print("   share of games between decks with equal records, by round:", np.round(eq / np.maximum(tot, 1), 3), "games", tot)
    print("   final records 0/1/2/3 wins:", np.round(np.bincount(np.round(w[played == 3]).astype(int), minlength=4) / (played == 3).sum(), 3), "(coin flips would give .125 .375 .375 .125; Swiss pairing gives the same for coins, but a real spread shows up less)")
