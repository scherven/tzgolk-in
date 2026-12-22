# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a8475c00f6a2bb5cd.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T09:42:14.204Z Bash -> $S/f3/land2.py
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cat > $S/f3/land2.py <<'PYEOF'
"""Second F28 landing: the hungry-player corn bonus, and BOARD_SCALE."""
p = 'src/eval.rs'
s = open(p).read()

old = """const GEAR_SCALE: [f32; 5] = [1.5, 1.0, 1.0, 1.0, 0.7];"""
new = """const GEAR_SCALE: [f32; 5] = [1.5, 1.0, 1.0, 1.0, 0.7];

/// Extra multiplier on the Palenque table for a player who cannot pay the next
/// food bill out of the corn already in hand.
///
/// [`GEAR_SCALE`] says the corn gear is worth half again what the table pays.
/// This says it is not worth the same to everyone. Once
/// [`CORN_INCOME_PER_ROUND`] went to zero, corn's worth to a player who is
/// short is the three points a head [`starvation_risk`] is charging them, and
/// to a player who is not it is a quarter point plus [`CORN_PREMIUM`]; a flat
/// multiplier cannot say that and a gate can. The test is the one
/// `starvation_risk` fires on, without its arithmetic.
///
/// Sharply peaked and dangerous either side: at `greedy:64`, 800 blocks, 0.5 is
/// +0.31, 1.0 is +1.48 and 2.0 is **−16.8 with a win rate of 0.024** — at 2.0 a
/// hungry player prices every jungle space at three times its printed worth and
/// does nothing else all game. HUNGRY_MEASUREMENT
/// `docs/FINDINGS-eval.md` F27b, F28c, F28f.
const HUNGRY_CORN: f32 = HUNGRY_VALUE;"""
assert old in s, "GEAR_SCALE not found"
s = s.replace(old, new, 1)

old = """fn space_value(g: &GameState, p: PlayerId, gear: Gear, pos: u8) -> f32 {
    GEAR_SCALE[gear as usize] * space_value_raw(g, p, gear, pos)
}"""
new = """fn space_value(g: &GameState, p: PlayerId, gear: Gear, pos: u8) -> f32 {
    space_value_scaled(g, p, gear, pos, hungry(g, p))
}

/// [`space_value`] with the hungry test already answered, so `board_position`
/// can hoist it out of its loop over the reachable gear.
fn space_value_scaled(g: &GameState, p: PlayerId, gear: Gear, pos: u8, hungry: bool) -> f32 {
    let mut scale = GEAR_SCALE[gear as usize];
    if hungry && gear == Gear::Palenque {
        scale *= 1.0 + HUNGRY_CORN;
    }
    scale * space_value_raw(g, p, gear, pos)
}

/// Whether `p` cannot pay the next food bill out of the corn in hand. The same
/// test [`starvation_risk`] fires on, without its arithmetic.
fn hungry(g: &GameState, p: PlayerId) -> bool {
    let pl = &g.players[p.idx()];
    let mouths = g.n_unlocked(p);
    let free = (pl.free_workers as usize).min(mouths);
    let each = 2u8.saturating_sub(pl.worker_discount);
    (mouths - free) as f32 * each as f32 > pl.corn as f32
}"""
assert old in s, "space_value body not found"
s = s.replace(old, new, 1)

# Hoist the hungry test out of `board_position`'s loop.
old = """        let mut worth = space_value(g, p, gear, pos.0);
        for j in (pos.0 + 1)..=reach {
            let waited = (j - pos.0) as f32 * TEMPO_PER_ROUND;
            worth = worth.max(space_value(g, p, gear, j) - waited);
        }"""
new = """        let mut worth = space_value_scaled(g, p, gear, pos.0, hungry);
        for j in (pos.0 + 1)..=reach {
            let waited = (j - pos.0) as f32 * TEMPO_PER_ROUND;
            worth = worth.max(space_value_scaled(g, p, gear, j, hungry) - waited);
        }"""
assert old in s, "board_position loop not found"
s = s.replace(old, new, 1)

old = """fn board_position(g: &GameState, p: PlayerId, rounds_left: f32) -> f32 {
    let mut v = 0.0;
    if rounds_left <= 0.0 {
        return 0.0;
    }
"""
new = """fn board_position(g: &GameState, p: PlayerId, rounds_left: f32) -> f32 {
    let mut v = 0.0;
    if rounds_left <= 0.0 {
        return 0.0;
    }
    // Once per position rather than once per space considered: the loop below
    // runs up to the width of a gear for every placed worker.
    let hungry = hungry(g, p);
"""
assert old in s, "board_position head not found"
s = s.replace(old, new, 1)
open(p, 'w').write(s)
print("landed HUNGRY_CORN")
PYEOF
echo written; date +%H:%M