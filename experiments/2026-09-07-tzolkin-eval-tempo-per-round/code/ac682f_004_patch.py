# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-ac682faa8e5b6c648.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T19:17:36.388Z Bash -> $W/lab/patch.py
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
W=$SP/evalx
cp $W/src/eval.rs $SP/eval_derived_table.rs
cp $SP/eval_baseline.rs $W/src/eval.rs
cat > $W/lab/patch.py <<'PY'
"""Apply one named variant to `src/eval.rs`, starting from the frozen baseline.

Variants are edits to the baseline, never to each other, so a combination is
spelled out as a list and two runs of the same name produce the same binary.
"""
import sys, os, re
W = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASE = os.path.join(os.path.dirname(W), "eval_baseline.rs")
DERIVED = os.path.join(os.path.dirname(W), "eval_derived_table.rs")

def rep(s, old, new, n=1):
    assert old in s, "anchor missing: " + old[:70]
    return s.replace(old, new, n)

def v_diff(s):
    """board_position pays a placed worker the *excess* over the generic action
    `engine_value` has already booked for it."""
    return rep(s, """        if pos.0 == last {
            worth *= 0.5;
        }
        v += worth;""",
"""        if pos.0 == last {
            worth *= 0.5;
        }
        // `engine_value` already pays every unlocked worker `ACTION_VALUE` per
        // `ROUNDS_PER_ACTION`, whether it is in hand or on a gear, so the space
        // is only worth what it beats a generic action by. Without the
        // subtraction a placed worker is paid for its next action twice, which
        // is measurable: one `Place` step is worth +0.96 of estimate and one
        // `Take` -4.64, over every legal child (`bin/evalab --midturn`).
        v += worth - ACTION_VALUE;""")

def v_top(s):
    return rep(s, "            worth *= 0.5;", "            worth *= 0.9;")

def v_chichen(s):
    return rep(s, """            if pos >= 1 && pos <= 9 && g.chichen_is_full(Pos(pos)) {
                // Foresight steps up to the next space instead.
                return if g.foresight(p) { 3.0 } else { 0.1 };
            }""",
"""            // A blocked space is not a dead worker, which is what the old
            // `0.1` said. `choices_for_worker` walks down the gear at a corn a
            // space and foresight looks one space *up*, so the worker is worth
            // the best space it can actually reach -- and `chichen_filled` says
            // which those are. The printed rewards climb faster than the corn a
            // step down costs, so the highest reachable free space always wins
            // and the search is one bit scan.
            let top = (pos + u8::from(g.foresight(p))).min(9);
            let free = (((1u32 << (top + 1)) - 1) & !1) & !(g.chichen_filled as u32);
            if free == 0 {
                return 0.0;
            }
            let j = (31 - free.leading_zeros()) as u8;
            if j != pos {
                let fee = if pos >= 10 || j > pos {
                    0.0
                } else {
                    (pos - j) as f32 * (1.0 / CORN_PER_POINT + CORN_PREMIUM)
                };
                return chichen_reward(j) - fee;
            }""")

def v_chichen_tbl(s):
    """The reward ladder as its own function, so the blocked-space walk can
    price a space the worker is not standing on."""
    s = rep(s, """            // The printed rewards, 4..13 points, less the skull spent.
            match pos {
                0 => 0.0,
                1 => 3.0,
                2 => 3.8,
                3 => 4.6,
                4 => 5.4,
                5 => 6.2,
                6 => 6.8,
                7 => 8.0,
                8 => 9.0,
                9 => 10.5,
                _ => 10.5,
            }
        }
    }
}""",
"""            chichen_reward(pos)
        }
    }
}

/// The printed Chichen rewards, 4..13 points, less the skull spent.
fn chichen_reward(pos: u8) -> f32 {
    match pos {
        0 => 0.0,
        1 => 3.0,
        2 => 3.8,
        3 => 4.6,
        4 => 5.4,
        5 => 6.2,
        6 => 6.8,
        7 => 8.0,
        8 => 9.0,
        _ => 10.5,
    }
}""")
    return s

def v_table(s):
    """The whole measured table, gates and all (`eval_derived_table.rs`)."""
    d = open(DERIVED).read()
    a = d.index("/// Point-equivalent of the action at one board space")
    b = d.index("/// A face-up monument the player is close to affording")
    blk = d[a:b]
    a2 = s.index("/// Point-equivalent of the action at one board space")
    b2 = s.index("/// A face-up monument the player is close to affording")
    s = s[:a2] + blk + s[b2:]
    # the constants the block needs
    s = rep(s, "/// What one round of one worker's throughput costs",
            "const STEP_DOWN: f32 = 1.0 / CORN_PER_POINT + CORN_PREMIUM;\n\n"
            "/// What one round of one worker's throughput costs")
    s = rep(s, "            worth *= 0.5;", "            worth *= TOP_SPACE_URGENCY;")
    s = rep(s, "/// A held Palenque tile,",
            "const TOP_SPACE_URGENCY: f32 = 0.9;\n\n/// A held Palenque tile,")
    return s

def const_setter(name):
    def f(s, value):
        return re.sub(rf"const {name}: f32 = [0-9.]+;", f"const {name}: f32 = {value};", s, count=1)
    return f

VARIANTS = {
    "base": lambda s: s,
    "diff": v_diff,
    "top": v_top,
    "chichen": lambda s: v_chichen(v_chichen_tbl(s)),
    "table": v_table,
}

if __name__ == "__main__":
    s = open(BASE).read()
    for name in sys.argv[1:]:
        if "=" in name:
            k, v = name.split("=")
            s = const_setter(k)(s, v)
        else:
            s = VARIANTS[name](s)
    open(os.path.join(W, "src/eval.rs"), "w").write(s)
    print("eval.rs <- " + " + ".join(sys.argv[1:] or ["base"]))
PY
cat > $W/lab/run.sh <<'SH'
#!/bin/bash
# One measured variant: patch, rebuild, A/B against the frozen baseline.
#   lab/run.sh <tag> <agent> <blocks*4 games> <variant...>
set -e
cd "$(dirname "$0")/.."
tag=$1; agent=$2; games=$3; shift 3
python3 lab/patch.py "$@"
cargo build --release --bin evalab 2>&1 | grep -E "^error" -A 8 && exit 1
mkdir -p out
./target/release/evalab --ab --agent "$agent" --games "$games" --out "out/$tag.jsonl" 2>/dev/null \
  | tail -7 | sed "s/^/[$tag] /"
SH
chmod +x $W/lab/run.sh
cd $W && python3 lab/patch.py base && cargo build --release --bin evalab 2>&1 | grep -E "^error" -A 5 | head -20
./target/release/evalab --eqcheck