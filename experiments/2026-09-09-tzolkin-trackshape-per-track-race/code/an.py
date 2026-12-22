#!/usr/bin/env python3
"""Read the per-track research-shape race, and apply the rule that was
registered before any of the data existed.

    ./an.py [out-dir]

Written 2026-09-09, BEFORE a single block was played. Everything in
`RULE` below is the pre-registration; `docs/FINDINGS-track-shape.md` §6 is the
same text in prose. Nothing here is tuned to the data because there is no data.

The block is the independent unit -- four games, one seed, the armed seat
rotating through all four positions -- exactly as in `bin/arena --mode solo`.
Null centred score 0. **Null win rate 0.25**, not 0.50.
"""
import glob, json, math, os, sys

# =======================================================================
# THE PRE-REGISTERED RULE
# =======================================================================
RULE = dict(
    # --- primary endpoint -------------------------------------------------
    primary="centred",              # score[armed seat] - mean(table), per block
    primary_arm="both",             # the arm the programme is powered for
    control_arm="mirror",           # the anti-shape control
    decided_ci=0.40,                # an arm's SCORE is DECIDED when its half-width <= this
    lands=0.40,                     # ... and CLAIMS POINTS when the interval is above 0
                                    #     and the mean is at least this
    no_harm=-0.10,                  # ... and DOES NO HARM when the lower bound is above this.
                                    #     `--probe` (logs/probe.txt) says the largest
                                    #     evaluator perturbation any arm makes is 0.51 points
                                    #     on a maxed track and 0.08 on the level-1 step the
                                    #     agent actually sees, against an estimate of ~11 and
                                    #     a final score of ~45. A large SCORE effect was never
                                    #     the prediction; R16 says so itself.
    shift_ci=0.02,                  # the MECHANISTIC endpoint is decided at this half-width
    # --- secondary, mechanistic ------------------------------------------
    # R16 predicts a shift in WHICH track, not in HOW MUCH. `shift` is
    #   (C levels, armed - baseline) - (R levels, armed - baseline)
    # per block, in levels per player-game.
    shift_min=0.05,                 # confirms only if the whole interval is above this
    tot_max=0.15,                   # |total-level change| must stay inside this, or the
                                    # arm is not scale-neutral in practice and the result
                                    # is confounded with the RESEARCH_SCALE sweep F54/F57
                                    # already rejected
    # --- the control's job ------------------------------------------------
    # For the primary arm to be BELIEVED, the paired difference (primary -
    # control) must be entirely above zero. F55: a treatment and its
    # anti-control landing on top of each other is how "the shape matters" was
    # separated from "any change of this magnitude moves the score", and it is
    # the check the BOARD_SCALE/TEMPLE_SCALE result passed and the `uses`
    # time-shape result failed.
    mirror_sep=0.0,
    # --- when a null does NOT refute --------------------------------------
    # The redistribution is fitted to MAXED tracks. If the agent essentially
    # never reaches level 2+, the games did not exercise the part of the table
    # that was measured, and a null is INCONCLUSIVE rather than a refutation.
    min_reach2=0.05,                # P(armed seat reaches level >= 2 on some track)
    # --- looks ------------------------------------------------------------
    looks="one, at the registered block count. docs/TRAINING.md on repeated looks.",
)

TRACKS = ["Agriculture", "Extraction", "Architecture", "Theology"]
A, R, C, T = 0, 1, 2, 3


# ---- statistics -------------------------------------------------------
def t_crit_95(df):
    """`record::t_crit_95`'s job, to two decimals. Normal for large df."""
    tab = {1: 12.71, 2: 4.30, 3: 3.18, 4: 2.78, 5: 2.57, 6: 2.45, 7: 2.36, 8: 2.31,
           9: 2.26, 10: 2.23, 12: 2.18, 15: 2.13, 20: 2.09, 25: 2.06, 30: 2.04,
           40: 2.02, 60: 2.00, 120: 1.98}
    if df <= 0:
        return float("inf")
    for k in sorted(tab):
        if df <= k:
            return tab[k]
    return 1.96


def summary(xs):
    n = len(xs)
    if n == 0:
        return dict(n=0, mean=float("nan"), ci=float("inf"))
    m = sum(xs) / n
    if n == 1:
        return dict(n=1, mean=m, ci=float("inf"))
    var = sum((x - m) ** 2 for x in xs) / (n - 1)
    se = math.sqrt(var) / math.sqrt(n)
    return dict(n=n, mean=m, ci=t_crit_95(n - 1) * se)


def fmt(s, w=8):
    if s["n"] == 0:
        return "%*s" % (w, "-")
    star = " *" if (s["mean"] - s["ci"]) * (s["mean"] + s["ci"]) > 0 else "  "
    return "%+*.3f [%+.3f, %+.3f]%s" % (w - 4, s["mean"], s["mean"] - s["ci"],
                                        s["mean"] + s["ci"], star)


# ---- data -------------------------------------------------------------
def load(d):
    """arm -> {seed -> block}. A duplicated seed is a two-writer bug; say so."""
    arms = {}
    for path in sorted(glob.glob(os.path.join(d, "*.jsonl"))):
        for line in open(path):
            line = line.strip()
            if not line:
                continue
            try:
                b = json.loads(line)
            except ValueError:
                continue
            arm = b.get("arm", os.path.basename(path).split("-")[0])
            key = (arm, b.get("agent", "?"))
            seen = arms.setdefault(key, {})
            if b["seed"] in seen:
                print("  WARNING: %s seed %d appears twice -- two writers on one "
                      "file (F52a). Keeping the first." % (arm, b["seed"]))
                continue
            seen[b["seed"]] = b
    return arms


def block_stats(b):
    """Every block-level scalar the rule names."""
    c_lv, b_lv = b["c_lv"], b["b_lv"]
    return dict(
        centred=b["centred"],
        vs_base=b["vs_base"],
        win=b["win"],
        shift=(c_lv[C] - b_lv[C]) - (c_lv[R] - b_lv[R]),
        tot=sum(c_lv) - sum(b_lv),
        c_tot=sum(c_lv),
        b_tot=sum(b_lv),
        dC=c_lv[C] - b_lv[C],
        dR=c_lv[R] - b_lv[R],
        dA=c_lv[A] - b_lv[A],
        dT=c_lv[T] - b_lv[T],
        early=sum(b["c_lv14"]),
        maxed=sum(b["c_max"]),
        bld=b["c_bld"] - b["b_bld"],
        reach2=b.get("c_reach2", 0.0),
        reach3=b.get("c_reach3", 0.0),
    )


def paired(x, y, field):
    """Same seeds only. Arms share a seed set by construction, so this is the
    matched comparison and it is much tighter than differencing two intervals."""
    seeds = sorted(set(x) & set(y))
    return [block_stats(x[s])[field] - block_stats(y[s])[field] for s in seeds]


# ---- report -----------------------------------------------------------
def main():
    d = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "out")
    arms = load(d)
    if not arms:
        print("no blocks on disk in %s yet." % d)
        print("\nThe rule, for the record:")
        for k, v in RULE.items():
            print("  %-12s %s" % (k, v))
        return

    print("\nblock = 4 games, one seed, armed seat in each position. "
          "null centred 0, null win 0.25.\n")
    hdr = ("  %-9s %-28s %5s  %-26s %-26s %-24s" %
           ("arm", "agent", "blk", "centred score", "shift (C-levels - R)", "total levels"))
    print(hdr)
    print("  " + "-" * (len(hdr) - 2))
    stats = {}
    for (arm, agent), blocks in sorted(arms.items()):
        S = [block_stats(b) for b in blocks.values()]
        get = lambda f: summary([s[f] for s in S])
        stats[(arm, agent)] = {f: get(f) for f in S[0]}
        print("  %-9s %-28s %5d  %-26s %-26s %-24s"
              % (arm, agent[:28], len(S), fmt(get("centred")), fmt(get("shift")),
                 fmt(get("tot"))))

    print("\n  per-track level change (armed seat minus the three HEAD seats), and behaviour")
    print("  %-9s %-24s %-24s %-24s %-24s %8s %8s" %
          ("arm", "dA", "dR (Extraction)", "dC (Architecture)", "dT", "P(lv>=2)", "d builds"))
    for (arm, agent), st in sorted(stats.items()):
        print("  %-9s %-24s %-24s %-24s %-24s %8.3f %8.2f" %
              (arm, fmt(st["dA"]), fmt(st["dR"]), fmt(st["dC"]), fmt(st["dT"]),
               st["reach2"]["mean"], st["bld"]["mean"]))

    print("\n  win rate (null 0.25) and points against the baseline seats")
    for (arm, agent), st in sorted(stats.items()):
        w = st["win"]
        print("  %-9s win %+.4f [%+.4f, %+.4f]  vs_base %s"
              % (arm, w["mean"], w["mean"] - w["ci"], w["mean"] + w["ci"],
                 fmt(st["vs_base"])))

    # ---- the rule ----------------------------------------------------
    print("\n" + "=" * 78)
    print("THE PRE-REGISTERED RULE, applied")
    print("=" * 78)
    agents = {a for (_, a) in arms}
    for agent in sorted(agents):
        byarm = {arm: blocks for (arm, ag), blocks in arms.items() if ag == agent}
        print("\n  agent %s" % agent)
        if "head" in byarm:
            nl = summary([block_stats(b)["centred"] for b in byarm["head"].values()])
            print("    null (arm head, %d blk): %s" % (nl["n"], fmt(nl)))
            print("      Every arm below is read against THIS, not against an assumed"
                  " zero (R4/R17.5:\n      rank_all_within's 2,500 ms deadline is not"
                  " reproducible under load).")
        prim, ctrl = RULE["primary_arm"], RULE["control_arm"]
        for arm in sorted(byarm):
            if arm == "head":
                continue
            S = [block_stats(b) for b in byarm[arm].values()]
            c = summary([s["centred"] for s in S])
            sh = summary([s["shift"] for s in S])
            tt = summary([s["tot"] for s in S])
            reach = summary([s["reach2"] for s in S])["mean"]
            verdict = []
            shd = sh["ci"] <= RULE["shift_ci"]
            if c["ci"] > RULE["decided_ci"]:
                need = int(math.ceil(c["n"] * (c["ci"] / RULE["decided_ci"]) ** 2))
                verdict.append("NOT YET DECIDED (half-width %.3f > %.2f; ~%d blocks would "
                               "reach it, %d more)" % (c["ci"], RULE["decided_ci"], need,
                                                       need - c["n"]))
            elif c["mean"] - c["ci"] > 0 and c["mean"] >= RULE["lands"]:
                verdict.append("score: CONFIRMS (interval above 0 and mean >= +%.2f)"
                               % RULE["lands"])
            elif c["mean"] - c["ci"] > 0:
                verdict.append("score: real but SMALL (interval above 0, mean %+.3f < +%.2f) "
                               "-- record it, do not land it on this alone"
                               % (c["mean"], RULE["lands"]))
            elif c["mean"] + c["ci"] < 0:
                verdict.append("score: WORSE than HEAD")
            else:
                verdict.append("score: INERT / REFUTES (interval brackets 0 at the "
                               "registered width)")
            if sh["mean"] - sh["ci"] >= RULE["shift_min"]:
                verdict.append("shift: CONFIRMS (C up over R by >= %.2f levels)" % RULE["shift_min"])
            elif sh["mean"] + sh["ci"] <= -RULE["shift_min"]:
                verdict.append("shift: WRONG DIRECTION")
            elif shd:
                verdict.append("shift: INERT at half-width %.3f -- REFUTES R16's mechanism: "
                               "re-pricing the tracks does not change which one the agent "
                               "picks" % sh["ci"])
            else:
                verdict.append("shift: not yet decided (half-width %.3f > %.2f)"
                               % (sh["ci"], RULE["shift_ci"]))
            # the landing gate
            if c["ci"] <= RULE["decided_ci"]:
                harm = c["mean"] - c["ci"] >= RULE["no_harm"]
                good = sh["mean"] - sh["ci"] >= RULE["shift_min"]
                neutral = abs(tt["mean"]) <= RULE["tot_max"]
                if harm and good and neutral:
                    verdict.append(">> LANDS (does no harm on score, does the predicted thing "
                                   "on behaviour, stays scale-neutral) -- subject to the "
                                   "control below")
                elif not harm:
                    verdict.append(">> DOES NOT LAND: costs points (lower bound %+.3f < %.2f)"
                                   % (c["mean"] - c["ci"], RULE["no_harm"]))
                elif not good:
                    verdict.append(">> DOES NOT LAND: no behavioural effect to justify it")
            if abs(tt["mean"]) > RULE["tot_max"]:
                verdict.append("!! NOT SCALE-NEUTRAL in practice (total levels moved %+.3f > %.2f):"
                               " confounded with the RESEARCH_SCALE axis F54/F57 rejected"
                               % (tt["mean"], RULE["tot_max"]))
            reach3 = summary([s["reach3"] for s in S])["mean"]
            if reach < RULE["min_reach2"]:
                verdict.append("!! INCONCLUSIVE, not refuted: the armed seat reached level 2 in"
                               " only %.1f%% of blocks, so these games barely exercised the"
                               " maxed-track weights the redistribution was fitted to"
                               " (level 3: %.1f%%)" % (100 * reach, 100 * reach3))
            print("    %-9s %s" % (arm, fmt(c)))
            for v in verdict:
                print("              - %s" % v)

        if prim in byarm and ctrl in byarm:
            dif = paired(byarm[prim], byarm[ctrl], "centred")
            s = summary(dif)
            print("\n    CONTROL, paired on seed: %s minus %s = %s over %d shared blocks"
                  % (prim, ctrl, fmt(s), s["n"]))
            if s["n"] < 30:
                print("      too few shared blocks to read.")
            elif s["mean"] - s["ci"] > RULE["mirror_sep"]:
                print("      PASSES. The anti-shape control is distinguishably worse, so what")
                print("      moved is the SHAPE and not the magnitude. This is the check the")
                print("      BOARD_SCALE/TEMPLE_SCALE result passed.")
            else:
                print("      FAILS. Treatment and anti-control are on top of each other, which")
                print("      is F55's exact failure mode: any positive reading of `%s` alone" % prim)
                print("      is VOID. Do not land it.")
        elif prim in byarm:
            print("\n    CONTROL: `%s` has no blocks. `%s` is UNINTERPRETABLE until it does."
                  % (ctrl, prim))

    print("\n  looks: %s" % RULE["looks"])


if __name__ == "__main__":
    main()
