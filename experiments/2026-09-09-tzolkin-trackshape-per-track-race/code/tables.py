#!/usr/bin/env python3
"""The twelve constants exist in three places. Prove they agree.

  1. `rs/src/bin/trackrace.rs`   -- what the measurement binary races
  2. `patches/harness.patch`     -- what the measurement binary is built from
  3. `patches/arm-*.patch`       -- what would actually LAND if an arm wins

A number that is right in (1) and (2) and wrong in (3) means the experiment
measured one thing and the repo shipped another, and nothing downstream would
catch it. So this is part of `run.sh check` and it exits non-zero on any
disagreement.

Run with no arguments.
"""
import os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = "/Users/simonchervenak/Documents/GitHub/tzgolk-in"
BINSRC = os.path.join(REPO, "rs/src/bin/trackrace.rs")
PATCHES = os.path.join(HERE, "patches")

TRACKS = ["Agriculture", "Extraction", "Architecture", "Theology"]
ARMS = ["head", "redist", "nostep2", "both", "mirror", "step2x"]
HEAD_STEPS = {"Agriculture": [0.35, 0.45, 0.75], "Extraction": [0.55, 0.65, 0.75],
              "Architecture": [0.30, 0.85, 0.80], "Theology": [0.45, 0.65, 0.90]}
HEAD_BONUS = 0.4

fail = []


def rows_from_rust(text, const):
    """Pull `const NAME: [[[f32; 3]; 4]; 6] = [ ... ];` out of Rust source."""
    m = re.search(r"const %s: \[\[\[f32; 3\]; 4\]; 6\] = \[(.*?)\n\];" % const, text, re.S)
    if not m:
        return None
    nums = [float(x) for x in re.findall(r"-?\d+\.\d+", m.group(1))]
    if len(nums) != 72:
        return None
    out = []
    for a in range(6):
        out.append({TRACKS[t]: nums[a * 12 + t * 3: a * 12 + t * 3 + 3] for t in range(4)})
    return out


def bonus_from_rust(text):
    m = re.search(r"const ARM_L2_BONUS: \[f32; 6\] = \[([^\]]*)\];", text)
    return [float(x) for x in m.group(1).split(",")] if m else None


def from_landing_patch(path):
    """Replay a landing patch's + lines onto the HEAD table."""
    steps = {t: list(v) for t, v in HEAD_STEPS.items()}
    bonus = HEAD_BONUS
    body = open(path).read()
    for line in body.splitlines():
        if not line.startswith("+"):
            continue
        m = re.search(r"\(Science::(\w+), (\d)\) => (\d+\.\d+),", line)
        if m:
            steps[m.group(1)][int(m.group(2)) - 1] = float(m.group(3))
        if re.search(r"^\+\s*v \+= (\d+\.\d+);", line):
            bonus = float(re.search(r"v \+= (\d+\.\d+);", line).group(1))
    # a deleted `if lvl == 2` block with no replacement `v +=` means bonus 0
    if "-        if lvl == 2 && horizon > 0.15 {" in body and \
       not re.search(r"^\+\s*v \+= \d+\.\d+;", body, re.M):
        bonus = 0.0
    return steps, bonus


def main():
    src = open(BINSRC).read()
    bin_steps = rows_from_rust(src, "ARM_STEPS")
    bin_bonus = bonus_from_rust(src)
    if bin_steps is None or bin_bonus is None:
        sys.exit("tables.py: could not read the table out of %s" % BINSRC)

    hp = open(os.path.join(PATCHES, "harness.patch")).read()
    # the harness patch's added lines, stripped of their leading '+'
    added = "\n".join(l[1:] for l in hp.splitlines() if l.startswith("+"))
    h_steps = rows_from_rust(added, "ARM_STEPS")
    h_bonus = bonus_from_rust(added)
    if h_steps is None or h_bonus is None:
        sys.exit("tables.py: could not read the table out of harness.patch")

    print("  %-9s %-13s %-22s %-22s %s" % ("arm", "track", "trackrace.rs", "harness.patch", "arm-*.patch"))
    for i, arm in enumerate(ARMS):
        land = None
        p = os.path.join(PATCHES, "arm-%s.patch" % arm)
        if os.path.exists(p):
            land = from_landing_patch(p)
        elif arm == "head":
            land = ({t: list(v) for t, v in HEAD_STEPS.items()}, HEAD_BONUS)
        for t in TRACKS:
            a = bin_steps[i][t]
            b = h_steps[i][t]
            c = land[0][t] if land else None
            ok = (a == b) and (c is None or a == c)
            if not ok:
                fail.append("%s/%s: %s vs %s vs %s" % (arm, t, a, b, c))
            print("  %-9s %-13s %-22s %-22s %-22s %s"
                  % (arm, t, a, b, c, "" if ok else "<<< MISMATCH"))
        okb = (bin_bonus[i] == h_bonus[i]) and (land is None or bin_bonus[i] == land[1])
        if not okb:
            fail.append("%s/bonus: %s vs %s vs %s"
                        % (arm, bin_bonus[i], h_bonus[i], land[1] if land else None))
        print("  %-9s %-13s %-22s %-22s %-22s %s"
              % (arm, "lvl==2 bonus", bin_bonus[i], h_bonus[i],
                 land[1] if land else None, "" if okb else "<<< MISMATCH"))
        tot = sum(sum(bin_steps[i][t]) for t in TRACKS)
        print("  %-9s %-13s total %.2f" % (arm, "", tot))

    if fail:
        print("\n  %d MISMATCHES:" % len(fail))
        for f in fail:
            print("   ", f)
        sys.exit(1)
    print("\n  table cross-check: OK — trackrace.rs, harness.patch and every "
          "landing patch carry the same twelve constants and the same bonus.")


if __name__ == "__main__":
    main()
