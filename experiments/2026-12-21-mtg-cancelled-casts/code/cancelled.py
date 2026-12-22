# How many of c08's decisions belong to casts it starts and then cancels? From logged self-play (net-study/hold-c08).
import numpy as np, glob, os, collections
L = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/net-study/hold-c08"
shards = sorted(glob.glob(L + "/c*/s*"))
print(len(shards), "shards;", sum(os.path.getsize(s + "/afeat.u8") for s in shards) >> 20, "MB of option rows")
NAMES = {0: "pass", 1: "land", 2: "cast", 3: "ability", 4: "attack", 5: "block", 6: "target", 7: "cards", 8: "keep", 9: "mulligan", 10: "mana", 11: "cancel", 12: "mode", 13: "other"}
tot = collections.Counter(); casts = canc = inside = steps_canc = games = 0; at = collections.Counter(); offered = 0; kinds = collections.Counter()
for s in shards:
    nl = np.fromfile(s + "/nlegal.u16", np.uint16).astype(np.int64); act = np.fromfile(s + "/act.u16", np.uint16)
    leg = np.fromfile(s + "/legal.u16", np.uint16); game = np.fromfile(s + "/game.u32", np.uint32); mover = np.fromfile(s + "/mover.u8", np.uint8)
    off = np.r_[0, np.cumsum(nl)]; d = os.path.getsize(s + "/afeat.u8") // len(leg)
    af = np.memmap(s + "/afeat.u8", np.uint8, "r", shape=(len(leg), d))
    grp = np.asarray(af[:, :14]).argmax(1); has = np.asarray(af[:, :14]).any(1)
    row = off[:-1] + act.astype(np.int64)  # act: position in the record's own list
    g = np.where(has[row], grp[row], 13)
    for k, v in zip(*np.unique(g, return_counts=True)): tot[NAMES[int(k)]] += int(v)
    canoffer = np.zeros(len(act), bool); np.logical_or.at(canoffer, np.repeat(np.arange(len(act)), nl), grp == 11); offered += int(canoffer.sum())
    games += len(np.unique(game))
    # A cast (or ability) is open from the choice until a cancel or the seat's next priority-type choice.
    open_ = {}
    for i in range(len(act)):
        k = (game[i], mover[i]); x = g[i]
        if x in (2, 3):
            casts += 1; open_[k] = [i]; kinds[NAMES[int(x)] + " started"] += 1
        elif x == 11:
            canc += 1
            if k in open_: kinds[NAMES[int(g[open_[k][0]])] + " cancelled"] += 1
            if k in open_: steps_canc += len(open_[k]) + 1; at[NAMES[int(g[open_[k][-1]])] if len(open_[k]) > 1 else "at once"] += 1; del open_[k]
        elif k in open_:
            if x in (6, 7, 10, 12, 13): open_[k].append(i)
            else: del open_[k]
n = sum(tot.values())
print(games, "games,", n, "decisions,", round(n / games, 1), "per game;", tot.most_common())
print(f"casts and abilities started {casts}, cancelled {canc} = {canc/casts:.1%}; decisions spent on cancelled ones {steps_canc} = {steps_canc/n:.1%} of all; cancel offered at {offered/n:.1%} of decisions")
print("last step before the cancel:", at.most_common())
print(dict(kinds), "spells:", round(kinds["cast cancelled"] / kinds["cast started"], 4), "abilities:", round(kinds["ability cancelled"] / kinds["ability started"], 4))
