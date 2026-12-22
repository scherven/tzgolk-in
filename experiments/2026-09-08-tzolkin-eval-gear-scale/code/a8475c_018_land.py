# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a8475c00f6a2bb5cd.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T09:05:54.396Z Bash -> $S/f3/land.py
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cat >> $S/f3/land.py <<'PYEOF'

# ---- starvation_risk prices the food day after the next one ----------------
s=open(p).read()
old = """fn starvation_risk(g: &GameState, p: PlayerId) -> f32 {
    let Some(next) = RESOURCE_DAYS
        .iter()
        .chain(POINT_DAYS.iter())
        .copied()
        .filter(|&d| d > g.day)
        .min()
    else {
        return 0.0;
    };

    let pl = &g.players[p.idx()];
    let mouths = g.n_unlocked(p);
    let free = (pl.free_workers as usize).min(mouths);
    let each = 2u8.saturating_sub(pl.worker_discount);
    if each == 0 {
        return 0.0;
    }
    let owed = (mouths - free) as f32 * each as f32;

    let rounds = (next - g.day) as f32;
    let expected = pl.corn as f32 + rounds * CORN_INCOME_PER_ROUND;
    let short = owed - expected;
    if short <= 0.0 {
        return 0.0;
    }
    // Every `each` corn short is one worker unfed.
    let unfed = short / each as f32;
    // Discount a shortfall that is still several rounds out — there is time to
    // fix it, but the search should still see it coming.
    let urgency = (1.0 / (1.0 + rounds * 0.25)).max(0.3);
    unfed * STARVE_POINTS * urgency
}"""
new = """fn starvation_risk(g: &GameState, p: PlayerId) -> f32 {
    let food_day = |after: u8| {
        RESOURCE_DAYS
            .iter()
            .chain(POINT_DAYS.iter())
            .copied()
            .filter(|&d| d > after)
            .min()
    };
    let Some(next) = food_day(g.day) else {
        return 0.0;
    };
    let pl = &g.players[p.idx()];
    let mouths = g.n_unlocked(p);
    let free = (pl.free_workers as usize).min(mouths);
    let each = 2u8.saturating_sub(pl.worker_discount);
    if each == 0 {
        return 0.0;
    }
    let owed = (mouths - free) as f32 * each as f32;

    let mut v = one_food_day(g, owed, each, next, 0.0);
    // And the day after that, which is the one the search cannot see. A player
    // who can pay this bill and has nothing coming scored zero risk before
    // this. The corn the first day eats is charged before the second is
    // priced, so this is the shortfall *after* feeding everyone once.
    if let Some(after) = food_day(next) {
        v += STARVE_NEXT2 * one_food_day(g, owed, each, after, owed);
    }
    v
}

/// Points expected to be lost on the food day at `day`, given a feeding bill of
/// `owed` and `spent` corn already committed to earlier days.
fn one_food_day(g: &GameState, owed: f32, each: u8, day: u8, spent: f32) -> f32 {
    let pl = &g.players[g.day_owner_unused()];
    let _ = pl;
    0.0
}"""
assert old in s, "starvation_risk not found"
PYEOF
echo staged