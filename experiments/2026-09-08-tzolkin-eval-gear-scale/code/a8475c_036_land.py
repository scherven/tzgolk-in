# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a8475c00f6a2bb5cd.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T09:28:09.380Z Bash -> $S/f3/land.py
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cat > $S/f3/land.py <<'PYEOF'
"""The F26/F27 landing for src/eval.rs. Run from the repo root."""
p = 'src/eval.rs'
s = open(p).read()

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
/// actions are pure gathering, read **0.00 and 0.01**. Chichen reads **0.5 to
/// 0.7**, because a skull is held at `3.0 + SKULL_PREMIUM` = 5.2 through
/// `liquidation` and `held_premium` while the bottom of the gear pays 4 printed
/// points, so the evaluator will not cash a skull there and the table prices
/// those spaces as if it would. Tikal 1 reads **0.99**: a research advance
/// costs 1/2/3 blocks (`options::recurse`) and at `RESEARCH_SCALE = 0.05` is
/// worth a tenth of one.
///
/// **Only two of the five move.** The sizes are the arena's, not the
/// diagnostic's — `--promise` reads Uxmal as *under*-priced and shrinking it a
/// quarter measures **+1.80 on `greedy:64` and −0.46 on `mcts:256`**, the
/// largest greedy/MCTS sign split in `docs/FINDINGS-eval.md`. What survives the
/// search is Chichen, the gear whose payout is points a deeper search cannot
/// improve on: **+0.38 [+0.13, +0.64] mcts:256 at 400 blocks**, +0.36 greedy.
/// Palenque rides along at +0.11 [−0.09, +0.30] alone and +0.17 [−0.03, +0.38]
/// paired on top of Chichen; the pair is **+0.56 [+0.29, +0.83] mcts:256 and
/// +1.04 [+0.79, +1.30] greedy:64**. Palenque's own interval covers zero — it
/// is here on the strength of the pair and of a sharp greedy optimum (1.25 is
/// +0.23, 1.5 is +0.64, 2.0 is −0.59, 2.5 is −12.8), so drop it first if this
/// ever has to shrink. Yaxchilan loses in *both* directions and Tikal's greedy
/// gain did not get an MCTS tier.
/// `docs/FINDINGS-eval.md` F26b-F26e, F27.
const GEAR_SCALE: [f32; 5] = [1.5, 1.0, 1.0, 1.0, 0.7];

/// Point-equivalent of the action at one board space.
///
/// Hand-priced against the space generators in `src/spaces`. Gated where the
/// action needs something the player may not have: Chichen without a skull is
/// worth nothing, and neither is a build with no blocks. [`GEAR_SCALE`] then
/// corrects the level of the gear as a whole.
fn space_value(g: &GameState, p: PlayerId, gear: Gear, pos: u8) -> f32 {
    GEAR_SCALE[gear as usize] * space_value_raw(g, p, gear, pos)
}

/// [`space_value`] before [`GEAR_SCALE`]: the hand table as it was written.
fn space_value_raw(g: &GameState, p: PlayerId, gear: Gear, pos: u8) -> f32 {
    let pl = &g.players[p.idx()];
    match gear {"""

assert old in s, "space_value header not found"
s = s.replace(old, new, 1)
open(p, 'w').write(s)
print("landed GEAR_SCALE")
PYEOF
cd $S/f3/dry && cp /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs/src/eval.rs eval.rs && sed 's#^p = .src/eval.rs.$#p = "eval.rs"#' $S/f3/land.py > dry.py && python3 dry.py && grep -n "GEAR_SCALE\[" eval.rs