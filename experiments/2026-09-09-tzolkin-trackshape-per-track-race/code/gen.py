#!/usr/bin/env python3
"""Generate every arm's .patch from ONE table.

The table below is the single source of truth for this experiment. It is
duplicated in exactly two other places -- `rs/src/bin/trackrace.rs` (the
measurement binary) and `harness.patch` (which this script also writes) -- and
`tables.py` diffs all three mechanically, so a typo in one cannot survive.

Nothing here touches the working tree. Patches are produced by diffing two
strings; `git show HEAD:rs/src/eval.rs` is the left-hand side.

    ./gen.py            write patches into ./patches/
"""
import os, re, subprocess, sys, difflib

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = subprocess.check_output(
    ["git", "-C", HERE if os.path.isdir(os.path.join(HERE, ".git")) else
     "/Users/simonchervenak/Documents/GitHub/tzgolk-in", "rev-parse", "--show-toplevel"],
    text=True).strip()
SRC = "rs/src/eval.rs"
OUT = os.path.join(HERE, "patches")

TRACKS = ["Agriculture", "Extraction", "Architecture", "Theology"]

# ---------------------------------------------------------------------------
# THE TABLE.  Per-track, per-level values of `research_step_value`.
#
# head    -- src/eval.rs as committed at the pinned rev.  Sums 1.55/1.95/1.95/2.00 = 7.45.
# redist  -- FINDINGS-research-value.md R16, verbatim.  Per-track sums moved into
#            the causal proportions (A 7.49 / R 4.51 / C 23.52 / T 15.96), total
#            held; within-track shares kept.  Sums 1.08/0.65/3.40/2.31 = 7.44.
# mirror  -- the EXACT reflection of `redist` about `head`: sum_mirror[t] =
#            2*sum_head[t] - sum_redist[t].  Same total, same |delta|, opposite
#            direction -- Extraction up, Architecture down.  Sums 2.02/3.25/0.50/1.69 = 7.46.
#            (head 7.45 / redist 7.44 / mirror 7.46: the +-0.01 is 2dp rounding on
#            R16's published numbers, worth <=0.0035 points at rs=0.05, uses<=7.
#            Recorded rather than fudged.)
# ---------------------------------------------------------------------------
STEPS = {
    "head":   {"Agriculture": [0.35, 0.45, 0.75], "Extraction":   [0.55, 0.65, 0.75],
               "Architecture":[0.30, 0.85, 0.80], "Theology":     [0.45, 0.65, 0.90]},
    "redist": {"Agriculture": [0.25, 0.31, 0.52], "Extraction":   [0.18, 0.22, 0.25],
               "Architecture":[0.52, 1.48, 1.40], "Theology":     [0.52, 0.75, 1.04]},
    "mirror": {"Agriculture": [0.46, 0.59, 0.97], "Extraction":   [0.92, 1.08, 1.25],
               "Architecture":[0.08, 0.21, 0.21], "Theology":     [0.38, 0.55, 0.76]},
}

# arm -> (which STEPS table, the `lvl == 2 && horizon > 0.15` bonus)
ARMS = {
    "head":    ("head",   0.4),
    "redist":  ("redist", 0.4),
    "nostep2": ("head",   0.0),
    "both":    ("redist", 0.0),
    "mirror":  ("mirror", 0.4),
    "step2x":  ("head",   0.8),
}
ARM_ORDER = ["head", "redist", "nostep2", "both", "mirror", "step2x"]

BONUS_BLOCK = """        if lvl == 2 && horizon > 0.15 {
            v += 0.4;
        }
"""

DELETE_NOTE = """        // **Deleted.** `docs/FINDINGS-research-value.md` R18 measured the depth
        // ladder on two tracks: causally the third level carries 65% of
        // Agriculture and 45% of Architecture, and this flat step put 56-61% of
        // the evaluator's whole opinion of a track's depth on level *two*.
        // Stripping it lands `research_step_value`'s own within-track shares
        // near the measured ones (Architecture 0.154/0.436/0.410 against a
        // causal 0.186/0.369/0.445).  `docs/FINDINGS-track-shape.md`.
"""


def head_source():
    return subprocess.check_output(["git", "-C", REPO, "show", "HEAD:" + SRC], text=True)


def retable(src, table):
    """Rewrite the twelve literals in `research_step_value`."""
    out = src
    for t in TRACKS:
        for lv in (1, 2, 3):
            old = STEPS["head"][t][lv - 1]
            new = table[t][lv - 1]
            pat = r"\(Science::%s, %d\) => %s," % (t, lv, re.escape("%.2f" % old))
            rep = "(Science::%s, %d) => %.2f," % (t, lv, new)
            n = len(re.findall(pat, out))
            if n != 1:
                sys.exit("gen.py: %s level %d matched %d times, expected 1" % (t, lv, n))
            out = re.sub(pat, rep, out)
    return out


def rebonus(src, bonus):
    if src.count(BONUS_BLOCK) != 1:
        sys.exit("gen.py: the lvl==2 block did not match exactly once")
    if bonus == 0.4:
        return src
    if bonus == 0.0:
        src = src.replace(BONUS_BLOCK, DELETE_NOTE)
        # `horizon` is used nowhere else in `engine_value`; keep the signature
        # so the call site is untouched, and silence the warning.  A landing
        # version should drop the parameter outright.
        old = "fn engine_value(g: &GameState, p: PlayerId, rounds_left: f32, horizon: f32) -> f32 {"
        new = "fn engine_value(g: &GameState, p: PlayerId, rounds_left: f32, _horizon: f32) -> f32 {"
        if src.count(old) != 1:
            sys.exit("gen.py: engine_value signature did not match exactly once")
        return src.replace(old, new)
    return src.replace(BONUS_BLOCK, BONUS_BLOCK.replace("v += 0.4;", "v += %.1f;" % bonus))


def diff(a, b, path=SRC):
    if a == b:
        sys.exit("gen.py: refusing to write an empty patch for " + path)
    d = list(difflib.unified_diff(a.splitlines(True), b.splitlines(True),
                                  fromfile="a/" + path, tofile="b/" + path, n=3))
    return "diff --git a/%s b/%s\n" % (path, path) + "".join(d)


# ---------------------------------------------------------------------------
# The harness: all six arms in one binary, selected per seat.
# ---------------------------------------------------------------------------
def harness_arm_tables():
    rows = []
    for arm in ARM_ORDER:
        tab = STEPS[ARMS[arm][0]]
        cells = ", ".join("[%.2f, %.2f, %.2f]" % tuple(tab[t]) for t in TRACKS)
        rows.append("    // %-8s %s\n    [%s],\n" % (arm, ARMS[arm][0], cells))
    return "".join(rows)


HARNESS_DECL = '''
// =======================================================================
// TRACK-SHAPE HARNESS -- MEASUREMENT ONLY, NOT FOR LANDING.
//
// `docs/FINDINGS-track-shape.md`.  One binary has one evaluator, so an arm and
// its HEAD control cannot race unless the arm is a property of something the
// evaluator can see.  `heuristic(g, p)` takes the player, so the arm is a
// property of the **seat**: every call site passes the seat whose position is
// being estimated (`one_ply` passes the mover, `Gradient::new` passes the
// mover, `HeuristicEvaluator` estimates all four and centres), so a seat mask
// is exactly "these two agents are playing each other".
//
// Thread-local, not global: `bin/trackrace` runs rotation blocks in parallel
// and two blocks in flight sit at different seatings.
//
// **Arm 0 is `head` and is bit-identical to the unpatched file** -- it returns
// through the original `research_step_value` and the original bonus constant.
// That is what makes the null run a real platform check.
// =======================================================================

/// Arm ids.  Index 0 must stay `head`.
pub const ARM_NAMES: [&str; 6] = ["head", "redist", "nostep2", "both", "mirror", "step2x"];

/// `research_step_value`'s twelve constants, per arm, `[track][level - 1]`.
/// Generated by `<scratch>/ts/gen.py`; `tables.py` diffs this against
/// `bin/trackrace`'s copy and against every landing patch.
const ARM_STEPS: [[[f32; 3]; 4]; 6] = [
ARM_STEPS_ROWS];

/// The `lvl == 2 && horizon > 0.15` step, per arm.
const ARM_L2_BONUS: [f32; 6] = [ARM_L2_ROW];

thread_local! {
    static ARMS: std::cell::Cell<[u8; N_PLAYERS]> =
        const { std::cell::Cell::new([0; N_PLAYERS]) };
}

/// Set this thread's seat -> arm mask for the game it is about to play.
pub fn set_arms(mask: [u8; N_PLAYERS]) {
    ARMS.with(|a| a.set(mask));
}

/// This thread's mask, for logging.
pub fn arms() -> [u8; N_PLAYERS] {
    ARMS.with(|a| a.get())
}

/// The arm table, for `bin/trackrace --table` to print and `tables.py` to diff.
pub fn arm_steps(arm: usize) -> [[f32; 3]; 4] {
    ARM_STEPS[arm]
}

/// The arm's level-2 bonus, for the same reason.
pub fn arm_l2_bonus(arm: usize) -> f32 {
    ARM_L2_BONUS[arm]
}

#[inline]
fn research_step_value_arm(s: Science, level: u8, arm: usize) -> f32 {
    if arm == 0 {
        // Bit-identical to the unpatched file.
        return research_step_value(s, level);
    }
    match level {
        1..=3 => ARM_STEPS[arm][s.idx()][level as usize - 1],
        _ => 0.0,
    }
}
'''

HARNESS_ANCHOR = "/// Per-use value of one research level, in points.\n"

HARNESS_LOOP_OLD = """    let uses = (rounds_left / 3.0).min(7.0);
    for s in Science::ALL {
        let lvl = g.level(p, s);
        for l in 1..=lvl {
            v += research_step_value(s, l) * uses * RESEARCH_SCALE;
        }
"""
HARNESS_LOOP_NEW = """    let uses = (rounds_left / 3.0).min(7.0);
    // TRACK-SHAPE HARNESS: one thread-local read per call, paid identically by
    // every arm including the null, so it cannot bias a comparison.
    let arm = ARMS.with(|a| a.get())[p.idx()] as usize;
    for s in Science::ALL {
        let lvl = g.level(p, s);
        for l in 1..=lvl {
            v += research_step_value_arm(s, l, arm) * uses * RESEARCH_SCALE;
        }
"""
HARNESS_BONUS_NEW = """        if lvl == 2 && horizon > 0.15 {
            v += ARM_L2_BONUS[arm];
        }
"""


def harness(src):
    rows = harness_arm_tables()
    decl = (HARNESS_DECL
            .replace("ARM_STEPS_ROWS", rows)
            .replace("ARM_L2_ROW", ", ".join("%.1f" % ARMS[a][1] for a in ARM_ORDER)))
    for probe, what in ((HARNESS_ANCHOR, "anchor"), (HARNESS_LOOP_OLD, "loop"),
                        (BONUS_BLOCK, "bonus")):
        if src.count(probe) != 1:
            sys.exit("gen.py: harness %s did not match exactly once" % what)
    src = src.replace(HARNESS_ANCHOR, decl.lstrip("\n") + "\n" + HARNESS_ANCHOR)
    src = src.replace(HARNESS_LOOP_OLD, HARNESS_LOOP_NEW)
    src = src.replace(BONUS_BLOCK, HARNESS_BONUS_NEW)
    return src


def main():
    os.makedirs(OUT, exist_ok=True)
    head = head_source()
    wrote = []
    for arm in ARM_ORDER:
        if arm == "head":
            continue
        tname, bonus = ARMS[arm]
        body = rebonus(retable(head, STEPS[tname]), bonus)
        p = os.path.join(OUT, "arm-%s.patch" % arm)
        with open(p, "w") as f:
            f.write(diff(head, body))
        wrote.append(p)
    p = os.path.join(OUT, "harness.patch")
    with open(p, "w") as f:
        f.write(diff(head, harness(head)))
    wrote.append(p)
    for p in wrote:
        print("%6d B  %s" % (os.path.getsize(p), os.path.basename(p)))


if __name__ == "__main__":
    main()
