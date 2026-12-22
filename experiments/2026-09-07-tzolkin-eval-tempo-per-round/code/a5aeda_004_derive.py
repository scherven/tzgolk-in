# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a5aeda26ce411a023.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T17:57:52.487Z Bash -> $S/derive.py
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/derive.py <<'PYEOF'
import sys
p='/Users/simonchervenak/Documents/GitHub/tzgolk-in/rs/src/eval.rs'
s=open(p).read()
def sub(old,new,n=1):
    global s
    assert s.count(old)==n, (s.count(old), repr(old[:100]))
    s=s.replace(old,new,1)

# ---- new constants -------------------------------------------------------
sub("""/// A held Palenque tile, which monuments #7 and #8 pay 4 each for.
const TILE_PREMIUM: f32 = 0.25;""",
"""/// A held Palenque tile, which monuments #7 and #8 pay 4 each for.
const TILE_PREMIUM: f32 = 0.25;

/// What one temple step is worth where a space hands one out, in points.
/// A step taken before day 14 is paid at *both* point days and can carry a
/// majority prize, so it is worth well over the 1-3 the track prints for it.
const TEMPLE_STEP_VALUE: f32 = 2.0;

/// What one corn is worth to a player who can still spend it: liquidation, plus
/// the placement depth and the feeding it buys. The same price `held_premium`
/// pays, so a space that yields corn and a hand that holds it agree.
const CORN_VALUE: f32 = 1.0 / CORN_PER_POINT + CORN_PREMIUM;

/// What one block is worth held: liquidation plus [`BLOCK_PREMIUM`].
#[inline]
fn block_value(r: Resource) -> f32 {
    r.corn_value() as f32 / CORN_PER_POINT + BLOCK_PREMIUM
}""")

# ---- board_position: one table per occupied gear, not one lookup per ride step
sub("""    for w in g.on_board(p) {
        let Some((gear, pos)) = g.loc(w).on_board() else {
            continue;
        };
        let last = gear.size() - 1;""",
"""    // One table per gear this player is actually standing on. The ride loop
    // below reads every space from a worker's position to the top, and two
    // workers on a gear read the same spaces, so deriving the gear once is what
    // keeps `space_value` affordable now that it prices real effects rather
    // than reading a constant table.
    let mut tables: [Option<[f32; MAX_GEAR_SPACES]>; 5] = [None; 5];

    for w in g.on_board(p) {
        let Some((gear, pos)) = g.loc(w).on_board() else {
            continue;
        };
        if tables[gear.idx()].is_none() {
            tables[gear.idx()] = Some(gear_values(g, p, gear));
        }
        let val = tables[gear.idx()].unwrap();
        let last = gear.size() - 1;""")
sub("""        let mut worth = space_value(g, p, gear, pos.0);
        for j in (pos.0 + 1)..=reach {
            let waited = (j - pos.0) as f32 * TEMPO_PER_ROUND;
            worth = worth.max(space_value(g, p, gear, j) - waited);
        }""",
"""        let mut worth = val[pos.idx()];
        for j in (pos.0 + 1)..=reach {
            let waited = (j - pos.0) as f32 * TEMPO_PER_ROUND;
            worth = worth.max(val[j as usize] - waited);
        }""")

# ---- replace space_value wholesale ---------------------------------------
start = s.index("/// Point-equivalent of the action at one board space.")
end = s.index("/// A face-up monument the player is close to affording")
new_block = '''/// Point-equivalent of the action at every space of one gear, for this player.
///
/// Computed a gear at a time because the free-choice spaces at the top repeat
/// every action below them: filling the array in order lets 6 and 7 read the
/// prefix instead of re-deriving it, and two workers on a gear share one table.
///
/// Palenque, Yaxchilan and Chichen Itza are **derived**, not tabulated. The
/// yields are the ones `src/spaces` actually emits — the jungle ladder, the
/// resource ladder, the nine skull spots — priced with the same corn and block
/// weights the rest of this file uses. Three things fall out of that which a
/// hand table could not say: a maxed agriculture track really is worth three
/// more corn on every green space, an exhausted jungle space is worth nothing
/// to a player without irrigation, and a Chichen space someone has already
/// filled is worth nothing at all.
///
/// Tikal and Uxmal stay hand-priced. Their generators are combinatorial —
/// `build_two` probes a state per building and the Uxmal mirror re-generates
/// four whole gears — and running them here would cost more than the
/// evaluation they are part of. What they get instead is gating: a build with
/// no blocks and a worker purchase with no locked worker are worth nothing.
fn gear_values(g: &GameState, p: PlayerId, gear: Gear) -> [f32; MAX_GEAR_SPACES] {
    let pl = &g.players[p.idx()];
    let mut v = [0.0f32; MAX_GEAR_SPACES];
    // The free-choice spaces repeat every action below them, so they are worth
    // the best of what has already been filled in.
    let best_below = |v: &[f32; MAX_GEAR_SPACES], upto: usize| {
        v[1..upto].iter().copied().fold(0.0f32, f32::max)
    };

    match gear {
        // `spaces/palenque.rs`. Space 1 is a plain blue corn space, space 2 a
        // green one with a tile under it, and 3-5 the jungle: corn or wood, one
        // tile each, the stack running out for good once it is taken.
        Gear::Palenque => {
            let green = g.corn_bonus(p, Color::Green) as f32;
            let woodb = g.resource_bonus(p, Resource::Wood) as f32;
            v[1] = (3.0 + g.corn_bonus(p, Color::Blue) as f32) * CORN_VALUE;
            v[2] = {
                let corn = (4.0 + green) * CORN_VALUE;
                if g.palenque[2].corn > 0 {
                    corn + TILE_PREMIUM
                } else if g.irrigation(p) {
                    corn
                } else {
                    0.0
                }
            };
            // JUNGLE in `spaces/palenque.rs`: 5/7/9 corn or 2/3/4 wood.
            for (i, &(cy, wy)) in [(5.0, 2.0), (7.0, 3.0), (9.0, 4.0)].iter().enumerate() {
                let st = g.palenque[i + 3];
                let mut best = 0.0f32;
                if st.wood > 0 {
                    best = (wy + woodb) * block_value(Resource::Wood) + TILE_PREMIUM;
                }
                let corn = (cy + green) * CORN_VALUE;
                if st.corn_showing() {
                    best = best.max(corn + TILE_PREMIUM);
                } else if g.irrigation(p) {
                    best = best.max(corn);
                }
                v[i + 3] = best;
            }
            let m = best_below(&v, 6);
            v[6] = m;
            v[7] = m;
        }
        // `spaces/yaxchilan.rs`: the resource ladder, and the game's only
        // repeatable skull.
        Gear::Yaxchilan => {
            let block = |r: Resource| {
                (1.0 + g.resource_bonus(p, r) as f32) * block_value(r)
            };
            v[1] = block(Resource::Wood);
            v[2] = block(Resource::Stone) + CORN_VALUE;
            v[3] = block(Resource::Gold) + 2.0 * CORN_VALUE;
            // Theology 3 turns this into two skulls. Worth nothing with an
            // empty bank, which is the generator's own guard.
            v[4] = if g.skulls_remaining > 0 {
                let n = 1.0 + f32::from(g.has_level(p, Science::Theology, 3));
                // Half the holding premium: a skull taken here still has to be
                // carried to Chichen Itza, which is another worker-action.
                n * (3.0 + SKULL_PREMIUM * 0.5)
            } else {
                0.0
            };
            v[5] = block(Resource::Gold) + block(Resource::Stone) + 2.0 * CORN_VALUE;
            let m = best_below(&v, 6);
            v[6] = m;
            v[7] = m;
        }
        // Research, construction and temples: the densest gear in the game, and
        // the one whose generator is far too expensive to run from here.
        Gear::Tikal => {
            let can_build = pl.n_blocks() >= 2;
            v[1] = 2.0;
            v[2] = if can_build { 3.2 } else { 0.4 };
            v[3] = 3.4;
            v[4] = if can_build { 5.2 } else { 0.6 };
            // Two temple steps, for one block.
            v[5] = if pl.n_blocks() >= 1 { 4.0 } else { 0.3 };
            let m = best_below(&v, 6);
            v[6] = m;
            v[7] = m;
        }
        Gear::Uxmal => {
            v[1] = if pl.corn >= 3 { 2.2 } else { 0.3 };
            v[2] = 1.1;
            // Buying a worker is the strongest early action on the board and
            // worthless once there is no locked worker left to buy.
            v[3] = if WORKERS_PER_PLAYER > g.n_unlocked(p) { 3.4 } else { 0.2 };
            v[4] = if pl.corn >= 4 { 3.0 } else { 0.3 };
            v[5] = if pl.corn >= 1 { 4.0 } else { 0.2 };
            let m = best_below(&v, 6);
            v[6] = m;
            v[7] = m;
        }
        // Chichen Itza pays in points directly, but only to a player holding a
        // skull and only on a space nobody has used.
        Gear::Chichen => {
            if pl.get(Resource::Skull) == 0 {
                return v;
            }
            // `SPOTS` in `spaces/chichen.rs`: printed points, and whether the
            // space also hands over a block of the player's choice. The skull
            // spent stops being 3 points of liquidation, so it comes off.
            const SPOTS: [(f32, bool); 9] = [
                (4.0, false), (5.0, false), (6.0, false),
                (7.0, false), (8.0, false), (8.0, true),
                (10.0, false), (11.0, true), (13.0, true),
            ];
            let spot = |i: usize| -> f32 {
                if g.chichen_is_full(Pos(i as u8 + 1)) {
                    return 0.0;
                }
                let (pts, block) = SPOTS[i];
                pts - 3.0
                    + TEMPLE_STEP_VALUE
                    + if block { block_value(Resource::Stone) } else { 0.0 }
            };
            for i in 0..9 {
                v[i + 1] = spot(i);
            }
            // Foresight offers the space one *above* the one stood on, whether
            // or not that one is free -- and from space 9 it offers all of them.
            if g.foresight(p) {
                let all = v[1..10].iter().copied().fold(0.0f32, f32::max);
                v[0] = v[1];
                for i in 1..9 {
                    v[i] = v[i].max(v[i + 1]);
                }
                v[9] = v[9].max(all);
            }
            // Space 10 is the free choice over the whole gear -- which is worth
            // nothing once every spot is filled. The old table paid it a flat
            // 10.5 whatever the board looked like.
            v[10] = v[1..10].iter().copied().fold(0.0f32, f32::max);
        }
    }
    v
}

'''
s = s[:start] + new_block + s[end:]

# imports
sub("use crate::state::{GameState, LAST_DAY, POINT_DAYS, RESOURCE_DAYS};",
    "use crate::state::{GameState, LAST_DAY, MAX_GEAR_SPACES, POINT_DAYS, RESOURCE_DAYS};")
open(p,'w').write(s)
print("patched")
PYEOF
echo staged; tail -6 /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/tasks/b36erauzw.output