"""More counts from the same no-floor games: how often the net breaks rules the floor has, and candidate rules it lacks.
usage: python counts2.py DATA_DIR
All from the options' fact bytes (mtg/ai/src/combat.rs, Declaration::facts). Per step, not per declaration.
Existing rules, as the no-floor net plays:
  lethal   an attack option makes the attack kill at the defender's best blocks (byte 19) and staying home doesn't; net stays
  survive  staying out leaves me dead at my best later blocks (byte 19), some block doesn't; net takes a dead option
  swing    attacking lets the counter-attack kill me (byte 22), staying doesn't; net attacks, and the attack isn't surely lethal
  land     a land can be played and the net passes priority instead (own turn)
Candidates:
  lost attacker  every possible blocker kills X, none of them dies, at least one exists, the attack isn't surely lethal; net attacks
  chump at high life   X dies, the attacker doesn't, and not blocking would leave 10 life or more; net blocks"""
import json, sys
from pathlib import Path
import numpy as np
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from shards import load_iteration
data = Path(sys.argv[1]); spec = json.loads((data / "spec.json").read_text()); L = 72
T = {}
def add(k, offered, taken): T.setdefault(k, [0, 0]); T[k][0] += int(offered.sum()); T[k][1] += int((offered & taken).sum())
games = 0
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    b = load_iteration(d, spec); af = b["afeat"]; nl = b["nlegal"]; n = len(nl); off = np.r_[0, np.cumsum(nl)][:-1]; ch = af[off + b["act"]]; games += int(b["n_games"])
    rec = np.repeat(np.arange(n), nl); f = af[:, L:L + 32]; kind = b["kind"]; cf = ch[:, L:L + 32]; mine = b["obs"][:, 1] == 1
    stay_row = f[:, 23] == 1
    def per_rec(mask, col=None):
        out = np.zeros(n, np.int32 if col is not None else bool)
        if col is None: out[np.unique(rec[mask])] = True
        else: out[rec[mask]] = f[mask, col]
        return out
    att, blk = kind[rec] == 1, kind[rec] == 2
    stay19_a = per_rec(att & stay_row, 19); stay22 = per_rec(att & stay_row, 22); stay19_b = per_rec(blk & stay_row, 19); stay16_b = per_rec(blk & stay_row, 16)
    stayed = cf[:, 23] == 1
    add("lethal attack declined", per_rec(att & ~stay_row & (f[:, 19] == 1) & (f[:, 6] == 0)) & (stay19_a == 0), stayed)
    add("survive: dead option taken", (kind == 2) & per_rec(blk & (f[:, 19] == 0)) & per_rec(blk & (f[:, 19] == 1)), cf[:, 19] == 1)
    add("swing back: attack taken", per_rec(att & ~stay_row & (f[:, 22] == 1) & (f[:, 19] == 0)) & (stay22 == 0), ~stayed & (cf[:, 22] == 1) & (cf[:, 19] == 0))
    land_offer = per_rec((kind[rec] == 0) & (af[:, 1] == 1))
    add("land: pass with a land to play (own turn)", land_offer & mine, ch[:, 0] == 1)
    lost = att & ~stay_row & (f[:, 6] == 0) & (f[:, 10] > 0) & (f[:, 9] == f[:, 10]) & (f[:, 11] == 0) & (f[:, 19] == 0)
    add("candidate, lost attacker: taken", per_rec(lost), ~stayed & (cf[:, 10] > 0) & (cf[:, 9] == cf[:, 10]) & (cf[:, 11] == 0) & (cf[:, 19] == 0))
    chump = blk & ~stay_row & (f[:, 3] > 0) & (f[:, 7] == 1) & (f[:, 8] == 0)
    add("candidate, chump at 10 life or more after: taken", per_rec(chump) & (stay16_b >= 30), ~stayed & (cf[:, 7] == 1) & (cf[:, 8] == 0))
print("games", games)
for k, (o, t) in T.items():
    print(f"{k:52s} offered {o / games:6.2f} a game, taken or declined against the rule {t / games:6.3f} a game ({100 * t / max(o, 1):.1f}%)")
