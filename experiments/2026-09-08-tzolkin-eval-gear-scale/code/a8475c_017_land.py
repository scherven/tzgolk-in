# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a8475c00f6a2bb5cd.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T09:04:39.502Z Bash -> $S/f3/land.py
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cat > $S/f3/land.py <<'PYEOF'
"""The F26 landing for src/eval.rs. Run from the repo root. Idempotent-checked."""
import sys
p='src/eval.rs'
s=open(p).read()

old = """/// Point-equivalent of the action at one board space.
///
/// Hand-priced against the space generators in `src/spaces`. Gated where the
/// action needs something the player may not have: Chichen without a skull is
/// worth nothing, and neither is a build with no blocks.
fn space_value(g: &GameState, p: PlayerId, gear: Gear, pos: u8) -> f32 {
    let pl = &g.players[p.idx()];
    match gear {"""
new = """/// Per-gear correction on the hand table, indexed by `Gear::ALL`:
/// Palenque, Yaxchilan, Tikal, Uxmal, Chichen.
///
/// The hand numbers are right *within* a gear and were wrong *between* gears,
/// and the reason is structural: [`space_value`] prices what a space hands over
/// and never what it charges. `evalab --promise`'s `dead` column measures the
/// consequence — the fraction of standing workers for which the evaluator,
/// offered the action, declines it and skips. Palenque and Yaxchilan, whose
/// actions are pure gathering, read **0.00 and 0.01**; Chichen reads 0.5 to
/// 0.7 because a skull is held at `3.0 + SKULL_PREMIUM` and the bottom of the
/// gear pays less than that; Tikal 1 reads **0.99** because a research advance
/// costs 1/2/3 blocks (`options::recurse`) and at `RESEARCH_SCALE = 0.05` is
/// worth less than one of them. So the gears that charge for their payout were
/// over-paid relative to the gears that do not.
///
/// The sizes are the arena's, not the diagnostic's: `--promise` had the sign
/// **wrong** on Uxmal, whose `want/table` reads under-priced and which wants to
/// shrink by a quarter. Each is a measured interior optimum at 800 blocks
/// (3,200 games) on `greedy:64`, confirmed on MCTS before landing —
/// Palenque +0.64 at 1.5 (1.25 is +0.23, 2.0 is −0.59, 2.5 falls off a cliff at
/// −12.8), Uxmal +1.89 at 0.7 on a 0.6..0.85 plateau (1.3 is −7.31), Chichen
/// +0.36 at 0.7 (0.5 is −0.21, 0.85 is +0.19). Yaxchilan loses in *both*
/// directions and stays at 1.0; Tikal's +0.34 at 1.15 did not survive.
/// `docs/FINDINGS-eval.md` F26b, F26c, F26e, F26f.
const GEAR_SCALE: [f32; 5] = [1.5, 1.0, 1.0, 0.7, 0.7];

/// Point-equivalent of the action at one board space.
///
/// Hand-priced against the space generators in `src/spaces`. Gated where the
/// action needs something the player may not have: Chichen without a skull is
/// worth nothing, and neither is a build with no blocks.
fn space_value(g: &GameState, p: PlayerId, gear: Gear, pos: u8) -> f32 {
    GEAR_SCALE[gear as usize] * space_value_raw(g, p, gear, pos)
}

/// [`space_value`] before [`GEAR_SCALE`]: the hand table as it was written.
fn space_value_raw(g: &GameState, p: PlayerId, gear: Gear, pos: u8) -> f32 {
    let pl = &g.players[p.idx()];
    match gear {"""
assert old in s, "space_value header not found"
s = s.replace(old, new)
open(p,'w').write(s)
print("landed GEAR_SCALE")
PYEOF
echo written; date +%H:%M; cat $S/f3/wave22.log 2>/dev/null; cat $S/f3/wave15.log 2>/dev/null