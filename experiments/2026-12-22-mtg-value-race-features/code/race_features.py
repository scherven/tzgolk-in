"""Hand-computed race features per record from `mtg-play extras` tokens, and the six-number count from the observation.
usage: python race_features.py DATA_DIR OUT_DIR   -> OUT_DIR/cNNN.npz (count, race, meta arrays), one per chunk with extras.done
Token columns: mtg/research/bridge2/EXTRAS.md. Observation: mtg/ai/src/play.rs (`side`: +0 life+20, +2 hand, +5 lands, +7 creatures,
+9 power, +10 toughness; mover at 48, opponent at 72)."""
import json, sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "selfplay" / "train"))
from shards import load_iteration

data, out = Path(sys.argv[1]), Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
spec = json.loads((data / "spec.json").read_text())
RACE = []


def seg_sum(x, rec, n):
    return np.bincount(rec, weights=x, minlength=n).astype(np.float32)


def unblocked(power, rec, n, blockers):
    """Sum of attack powers left when the defender's `blockers` (per record) each stop the biggest remaining attacker."""
    order = np.lexsort((-power, rec)); r = rec[order]; p = power[order]
    start = np.r_[0, np.flatnonzero(r[1:] != r[:-1]) + 1]
    rank = np.arange(len(r)) - np.repeat(start, np.diff(np.r_[start, len(r)]))
    return seg_sum(p * (rank >= blockers[r]), r, n)


def chunk(d):
    b = load_iteration(d, spec); n = len(b["act"]); obs = b["obs"].astype(np.float32)
    shards = sorted(d.glob("s[0-9]*"))
    tn = np.concatenate([np.fromfile(s / "tok.n.u16", "<u2") for s in shards]).astype(np.int64)
    f = np.concatenate([np.fromfile(s / "tok.f.i8", np.int8).reshape(-1, 26) for s in shards]).astype(np.int32)
    assert len(tn) == n and tn.sum() == len(f)
    rec = np.repeat(np.arange(n), tn)
    me, opp = obs[:, 48:72], obs[:, 72:96]
    count = np.stack([me[:, 0] - opp[:, 0], me[:, 2] - opp[:, 2], me[:, 5] - opp[:, 5], me[:, 7] - opp[:, 7], me[:, 9] - opp[:, 9],
                      me[:, 10] - opp[:, 10]], 1)
    bf, hand = f[:, 0] == 1, f[:, 0] == 0
    cre = bf & (f[:, 19] & 1 > 0); land = f[:, 19] & 2 > 0
    fly = f[:, 20] & 1 > 0; reach = f[:, 21] & 1 > 0; haste = f[:, 21] & 2 > 0; defender = f[:, 21] & 8 > 0
    pw, tg = np.maximum(f[:, 5], 0).astype(np.float32), np.maximum(f[:, 6], 0).astype(np.float32)
    feats, names = [], []

    def add(name, x):
        feats.append(np.asarray(x, np.float32)); names.append(name)
    life = {1: me[:, 0] - 20, 0: opp[:, 0] - 20}
    side = {}
    for mine, tag in ((1, "me"), (0, "op")):
        s = f[:, 1] == mine; c = cre & s
        can_att = c & ~defender & ((f[:, 4] == 0) | haste)
        side[tag] = dict(
            air=seg_sum(pw * (can_att & fly), rec, n), ground_mask=can_att & ~fly, air_mask=can_att & fly,
            blockers=np.bincount(rec[c], minlength=n), air_blockers=np.bincount(rec[c & (fly | reach)], minlength=n),
            untapped_blockers=np.bincount(rec[c & (f[:, 3] == 0)], minlength=n))
        add(f"{tag}_att_power", seg_sum(pw * can_att, rec, n)); add(f"{tag}_fly_power", side[tag]["air"])
        add(f"{tag}_blockers", side[tag]["blockers"]); add(f"{tag}_untapped_blockers", side[tag]["untapped_blockers"])
        add(f"{tag}_air_blockers", side[tag]["air_blockers"])
        add(f"{tag}_max_power", np.maximum.reduceat(np.r_[pw * c, 0], np.r_[0, np.cumsum(tn)][:-1].clip(max=len(pw))) * (tn > 0))
        add(f"{tag}_deathtouch", np.bincount(rec[c & (f[:, 20] & 8 > 0)], minlength=n))
        add(f"{tag}_lifelink_power", seg_sum(pw * (c & (f[:, 20] & 16 > 0)), rec, n))
        add(f"{tag}_first_strike", np.bincount(rec[c & (f[:, 20] & 6 > 0)], minlength=n))
        add(f"{tag}_other_permanents", np.bincount(rec[bf & s & ~cre & ~land], minlength=n))
    for a, d_, la in (("me", "op", life[0]), ("op", "me", life[1])):
        g = unblocked(pw[side[a]["ground_mask"]], rec[side[a]["ground_mask"]], n, side[d_]["blockers"])
        ar = unblocked(pw[side[a]["air_mask"]], rec[side[a]["air_mask"]], n, side[d_]["air_blockers"])
        dmg = g + ar
        add(f"{a}_unblocked", dmg); add(f"{a}_unblocked_air", ar)
        add(f"{a}_clock", np.minimum(np.maximum(la, 0) / np.maximum(dmg, 0.34), 12.0))
        add(f"{a}_lethal_next", dmg >= np.maximum(la, 1))
    k = {nm: i for i, nm in enumerate(names)}
    add("clock_diff", feats[k["op_clock"]] - feats[k["me_clock"]])
    # The mover's hand: what it can still do.
    hm = hand & (f[:, 1] == 1)
    lands = me[:, 5][rec]
    nonland = hm & ~land
    add("hand_lands", np.bincount(rec[hm & land], minlength=n))
    add("hand_castable", np.bincount(rec[nonland & (f[:, 22] <= lands)], minlength=n))
    add("hand_stuck", np.bincount(rec[nonland & (f[:, 22] > lands + 1)], minlength=n))
    add("hand_mana_value", seg_sum(f[:, 22] * nonland, rec, n))
    add("hand_instants", np.bincount(rec[hm & (f[:, 19] & 32 > 0)], minlength=n))
    add("my_untapped_lands", me[:, 6]); add("op_untapped_lands", opp[:, 6]); add("op_hand", opp[:, 2]); add("my_hand", me[:, 2])
    add("my_life", life[1]); add("op_life", life[0])
    global RACE
    RACE = names
    real = b["score_rel"][:, 0] - b["score_rel"][:, 1]
    np.savez_compressed(out / f"{d.name}.npz", count=count.astype(np.float32), race=np.stack(feats, 1), turn=b["obs"][:, 0],
                        active=b["obs"][:, 1], phase=b["obs"][:, 3:16], stack=b["obs"][:, 432], game=b["game"], mover=b["mover"],
                        kind=b["kind"], real=real.astype(np.float32))
    print(d.name, n, "records", flush=True)


for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    if (d / "extras.done").exists() and not (out / f"{d.name}.npz").exists():
        chunk(d)
(out / "race_names.json").write_text(json.dumps(RACE)) if RACE else None
