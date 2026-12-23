"""Counts from no-floor self-play (play-steps i00080, 20,000 games) for three open questions.
usage: python counts.py DATA_DIR
1. Instant-speed play: of a seat's spells and abilities, the share started on the opponent's turn, and on its own turn
   outside the main phases with an empty stack.
2. Candidate fact "free block": block steps where some block leaves the blocker alive (the attacker can't kill it, byte 7 = 0)
   and the net stays out; split by whether the blocker would also kill the attacker (byte 9).
3. Candidate advice "free attack": attack steps where no creature of theirs could block this one (byte 10 = 0), the
   counter-attack's least damage is the same either way, and the net stays home."""
import json, sys
from pathlib import Path
import numpy as np
REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "selfplay" / "train"))
from shards import load_iteration
data = Path(sys.argv[1]); spec = json.loads((data / "spec.json").read_text()); L = 72
tot = dict(cast=0, cast_opp=0, cast_own_nonmain=0, land=0, land_opp=0, blocks=0, free_block=0, free_block_declined=0, free_kill=0, free_kill_declined=0,
           attacks=0, free_attack=0, free_attack_declined=0, games=0)
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    b = load_iteration(d, spec); af = b["afeat"]; nl = b["nlegal"]; off = np.r_[0, np.cumsum(nl)][:-1]; chosen = af[off + b["act"]]
    mine = b["obs"][:, 1] == 1; phase = b["obs"][:, 3:16]; kind = b["kind"]; tot["games"] += int(b["n_games"])
    cast = (kind == 0) & ((chosen[:, 2] == 1) | (chosen[:, 3] == 1)); land = (kind == 0) & (chosen[:, 1] == 1)
    tot["cast"] += int(cast.sum()); tot["cast_opp"] += int((cast & ~mine).sum()); tot["land"] += int(land.sum()); tot["land_opp"] += int((land & ~mine).sum())
    main = phase[land].sum(0).argsort()[-2:] if land.any() else []        # the two phase bytes lands are played in = the main phases
    tot["cast_own_nonmain"] += int((cast & mine & (phase[:, main].sum(1) == 0)).sum())
    rec = np.repeat(np.arange(len(nl)), nl); f = af[:, L:L + 32]
    for name, k in (("blocks", 2), ("attacks", 1)):
        m = kind == k; tot[name] += int(m.sum())
    stay = chosen[:, L + 23] == 1
    # free block: an option that blocks (byte 3 > 0: an attacker's power is given) with byte 7 == 0
    is_block = (kind[rec] == 2) & (f[:, 23] == 0) & (f[:, 3] > 0)
    fb = np.zeros(len(nl), bool); fb[np.unique(rec[is_block & (f[:, 7] == 0)])] = True
    fk = np.zeros(len(nl), bool); fk[np.unique(rec[is_block & (f[:, 7] == 0) & (f[:, 9] == 1)])] = True
    tot["free_block"] += int(fb.sum()); tot["free_block_declined"] += int((fb & stay).sum()); tot["free_kill"] += int(fk.sum()); tot["free_kill_declined"] += int((fk & stay).sum())
    is_att = (kind[rec] == 1) & (f[:, 23] == 0)
    stay_back = np.zeros(len(nl), np.int32); srow = (kind[rec] == 1) & (f[:, 23] == 1); stay_back[rec[srow]] = f[srow, 21]
    free = is_att & (f[:, 10] == 0) & (f[:, 6] == 0) & (f[:, 0] > 1) & (f[:, 21] <= stay_back[rec])
    fa = np.zeros(len(nl), bool); fa[np.unique(rec[free])] = True
    tot["free_attack"] += int(fa.sum()); tot["free_attack_declined"] += int((fa & stay).sum())
g = tot["games"]; pct = lambda a, b: f"{100 * a / max(b, 1):.1f}%"
print(f"games {g}")
print(f"lands played on the opponent's turn (must be 0): {tot['land_opp']} of {tot['land']}")
print(f"spells and abilities started: {tot['cast'] / g:.1f} a game; on the opponent's turn {pct(tot['cast_opp'], tot['cast'])}; on the seat's own turn outside its main phases {pct(tot['cast_own_nonmain'], tot['cast'])}")
print(f"block steps {tot['blocks'] / g:.1f} a game; with a block the blocker survives: {tot['free_block'] / g:.2f} a game, declined {pct(tot['free_block_declined'], tot['free_block'])}")
print(f"   of those, the blocker also kills the attacker alone: {tot['free_kill'] / g:.2f} a game, declined {pct(tot['free_kill_declined'], tot['free_kill'])}")
print(f"attack steps {tot['attacks'] / g:.1f} a game; nothing can block this creature and the counter-attack is no worse: {tot['free_attack'] / g:.2f} a game, declined {pct(tot['free_attack_declined'], tot['free_attack'])}")
