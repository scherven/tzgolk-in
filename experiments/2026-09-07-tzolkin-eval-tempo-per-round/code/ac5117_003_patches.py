# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ac51170af3d8284f3.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T18:18:15.237Z Bash -> "$S/lab/patches.py"
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad"; cat > "$S/lab/patches.py" <<'PY'
"""Named, composable edits to src/eval.rs.

    python3 patches.py <base.rs> <out.rs> name [name ...]
    python3 patches.py <base.rs> <out.rs> const:ACTION_VALUE=0.4 food

Every patch asserts its anchor text is present exactly once, so a variant that
silently failed to apply cannot be measured and reported as a null result.
"""
import sys, re

def _sub(s, old, new):
    assert s.count(old) == 1, f"anchor x{s.count(old)}: {old[:80]!r}"
    return s.replace(old, new, 1)

P = {}
def patch(f):
    P[f.__name__] = f
    return f

# ---------------------------------------------------------------- food ----
@patch
def food(s):
    """Charge the meals, not just credit the discounts."""
    return _sub(s, """    let saved = pl.free_workers as f32 * 2.0
        + (pl.worker_discount as f32).min(2.0) * workers;
    v += saved * food_days_left / CORN_PER_POINT;""",
"""    // ...and every one of them has to be fed on every food day still to come,
    // which is what makes the sixth worker a decision rather than a freebie.
    // This used to credit the *discounts* without ever charging the meals, so
    // an extra mouth was pure upside: `engine` fits the realised score with a
    // centred coefficient of -1.22, negative in every day bucket.
    let each = 2.0 - (pl.worker_discount as f32).min(2.0);
    let fed = (workers - pl.free_workers as f32).max(0.0);
    v -= fed * each * food_days_left / CORN_PER_POINT;""")

# ------------------------------------------------------------ monument ----
@patch
def monu(s):
    """Monuments #2/#4/#5 count themselves; without that they are invisible."""
    return _sub(s, """        let pays = (d.score)(g, p) as f32;
        if pays <= 0.0 {
            continue;
        }""",
"""        // ...evaluated against a player who does not own it yet, so #2, #4
        // and #5 -- which pay 4 per building *and monument* of their colour,
        // counting themselves -- come out one card short. Adding that 4 back is
        // not a refinement: without it `pays` is 0 for a player holding no
        // building of the colour, the `<= 0` test drops the card, and a
        // monument two blocks away is invisible. It shows in the calibration as
        // a term whose mean is 0.20 and whose centred coefficient is 6.78.
        let mut pays = (d.score)(g, p) as f32;
        if matches!(id.0, 2 | 4 | 5) {
            pays += 4.0;
        }
        if pays <= 0.0 {
            continue;
        }""")

# --------------------------------------------------------- differential ----
@patch
def diff1(s):
    """board_position prices a placed worker's *next* action; engine must not."""
    return _sub(s, """    let actions_each = (rounds_left / ROUNDS_PER_ACTION).min(6.0);
    let workers = g.n_unlocked(p) as f32;
    v += workers * actions_each * ACTION_VALUE;""",
"""    let actions_each = (rounds_left / ROUNDS_PER_ACTION).min(6.0);
    let workers = g.n_unlocked(p) as f32;
    // ...*after* the one it is standing on. `board_position` pays a placed
    // worker the full value of the space it will take, so paying the generic
    // action here as well counted that action twice; the doc comment on
    // `board_position` claimed the term was a differential but the code never
    // subtracted anything. Only the actions beyond the next one are new here.
    let on_board = g.on_board(p).count() as f32;
    v += (workers * actions_each - on_board) * ACTION_VALUE;""")

def main():
    base, out, names = sys.argv[1], sys.argv[2], sys.argv[3:]
    s = open(base).read()
    for n in names:
        if n.startswith("const:"):
            k, val = n[6:].split("=")
            pat = re.compile(rf"^const {k}: f32 = [-0-9.]+;", re.M)
            assert len(pat.findall(s)) == 1, f"no const {k}"
            s = pat.sub(f"const {k}: f32 = {val};", s)
        else:
            s = P[n](s)
    open(out, "w").write(s)
    print(f"{out.split('/')[-1]} <- {base.split('/')[-1]} + {' '.join(names)}")

main()
PY
echo ok