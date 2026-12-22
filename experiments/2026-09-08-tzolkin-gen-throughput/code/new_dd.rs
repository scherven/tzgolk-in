// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a4ed4fe3d8833e5fe.jsonl
// line 125, 2026-09-08T04:11:39.812Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/gen/new_dd.rs
// (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
pub fn dominated_dedup(mut v: Vec<Choice>) -> Vec<Choice> {
    // SCRATCH: measurement switch, delete with src/bin/movestats.rs.
    if !pruning_on() {
        return dedup(v);
    }
    // One element cannot dominate anything and is already in order; the p50
    // space returns a list this short, so the early exit is most of the calls.
    if v.len() < 2 {
        return v;
    }
    // SCRATCH: measurement switch, delete with src/bin/movestats.rs.
    let wide = wide_pruning_on();

    // Summarise every choice once instead of re-deriving the key inside a
    // comparator. The old shape spent 21% of all generation time in
    // `Iterator::cmp_by`, comparing two filtered effect iterators O(n log n)
    // times per list, and another 15% in the comparator that drove it; the
    // summary is one linear pass and the sort then compares two `u64`s.
    let mut scratch = SCRATCH.take();
    let keys = &mut scratch.keys;
    keys.clear();
    keys.extend(v.iter().map(|c| Key::of(c, wide)));

    let idx = &mut scratch.idx;
    idx.clear();
    idx.extend(0..v.len() as u32);
    // Same order the comparator used to impose: group, then total wealth moved
    // descending -- a dominator moves at least as much on every axis and so
    // also in total, which turns the Pareto front into one forward pass -- then
    // the choice itself, so that two spellings of one position always leave the
    // same survivor.
    idx.sort_unstable_by(|&a, &b| {
        let (ka, kb) = (&keys[a as usize], &keys[b as usize]);
        ka.group
            .cmp(&kb.group)
            .then_with(|| kb.sum.cmp(&ka.sum))
            .then_with(|| v[a as usize].cmp(&v[b as usize]))
    });

    let keep = &mut scratch.keep;
    keep.clear();
    keep.resize(v.len(), false);
    let front = &mut scratch.front;
    let mut i = 0usize;
    while i < idx.len() {
        let g = keys[idx[i] as usize].group;
        let mut j = i + 1;
        while j < idx.len() && keys[idx[j] as usize].group == g {
            j += 1;
        }
        front.clear();
        for s in &idx[i..j] {
            let r = *s as usize;
            let w = keys[r].w;
            // Equal vectors count as dominated: identical key and identical net
            // means an identical position, so the first spelling stands for all
            // of them. That collapses pairs plain `dedup` misses, such as the
            // mirror's `-1 corn, +3 corn` against a bare `+2 corn`.
            //
            // `group` is a 64-bit digest, so a collision would put two
            // genuinely different actions in one group and could drop a legal
            // move. Confirming the real key before a prune fires -- and only
            // then, which over 27M edges is a few compares per list rather than
            // n log n -- makes the digest an accelerator and never the rule.
            if front
                .iter()
                .any(|&(f, fw)| (0..N_WEALTH).all(|k| fw[k] >= w[k]) && same_group(&v[f], &v[r], wide))
            {
                continue;
            }
            front.push((r, w));
            keep[r] = true;
        }
        i = j;
    }

    // Compact in place, then back into `Choice` order -- what every other
    // generator returns, and what makes the traversal order of `legal_moves`
    // stable.
    let mut w = 0usize;
    for r in 0..v.len() {
        if keep[r] {
            v.swap(w, r);
            w += 1;
        }
    }
    v.truncate(w);
    SCRATCH.put(scratch);
    v.sort_unstable();
    v
}

/// What a choice looks like to the dominance test, computed in one pass.
///
/// `group` digests the *structural* effects in order -- everything that is not
/// liquid wealth -- with the skip flag folded in, because "pick the worker up
/// and do nothing" is one of the three options the rules name and must never be
/// priced away by a space whose action is pure corn (`Palenque 1`). `w` is the
/// net the dominance test compares and `sum` orders the sweep.
#[derive(Clone, Copy)]
struct Key {
    group: u64,
    w: [i32; N_WEALTH],
    sum: i32,
}

impl Key {
    #[inline]
    fn of(c: &Choice, wide: bool) -> Key {
        // A distinct seed rather than a flag field: the skip is the only empty
        // effect list, so seeding it apart is what keeps it out of the group of
        // every all-wealth choice at zero extra cost in the sweep.
        let mut group: u64 = if c.0.is_empty() { 0x9e37_79b9_7f4a_7c15 } else { 0 };
        let mut w = [0i32; N_WEALTH];
        for &e in &c.0 {
            match e {
                Effect::Corn(n) => {
                    w[0] += n as i32;
                    continue;
                }
                Effect::Res(r, n) if wide && r != Resource::Skull => {
                    w[1 + r.idx()] += n as i32;
                    continue;
                }
                Effect::Points(n) if wide => {
                    w[4] += n as i32;
                    continue;
                }
                _ => {}
            }
            group ^= pack(e) as u64;
            group = group.wrapping_mul(0xff51_afd7_ed55_8ccd);
            group ^= group >> 33;
        }
        let sum = w[0] + w[1] + w[2] + w[3] + w[4];
        Key { group, w, sum }
    }
}

/// The exact test the digest stands in for: same skip flag, same structural
/// effects in the same order. Only reached when a prune is about to fire.
#[inline]
fn same_group(a: &Choice, b: &Choice, wide: bool) -> bool {
    a.0.is_empty() == b.0.is_empty()
        && a.0
            .iter()
            .filter(|e| !is_wealth(e, wide))
            .cmp(b.0.iter().filter(|e| !is_wealth(e, wide)))
            .is_eq()
}

/// One effect as a `u32`, order-isomorphic to `Effect`'s derived `Ord`.
///
/// The vocabulary is 14 variants whose widest payload is a 16-bit corn delta,
/// so tag and payload fit a word with room to spare, and every field is either
/// a fieldless enum (declaration order, which is what the derive compares) or a
/// `u8` newtype. Biasing the signed fields keeps the packed order the same as
/// the derived one; `packed_order_matches_derived_ord` in `tests/rules.rs`
/// holds that.
#[inline]
pub(crate) fn pack(e: Effect) -> u32 {
    let (tag, payload): (u32, u32) = match e {
        Effect::Corn(n) => (0, (n as i32 + 32_768) as u32),
        Effect::SetCorn(n) => (1, n as u32),
        Effect::Res(r, n) => (2, ((r as u32) << 9) | (n as i32 + 128) as u32),
        Effect::Points(n) => (3, (n as i32 + 128) as u32),
        Effect::TempleStep(t, n) => (4, ((t as u32) << 9) | (n as i32 + 128) as u32),
        Effect::AdvanceResearch(s) => (5, s as u32),
        Effect::UnlockWorker => (6, 0),
        Effect::FreeWorker(n) => (7, (n as i32 + 128) as u32),
        Effect::WorkerDiscount(n) => (8, (n as i32 + 128) as u32),
        Effect::TakePalenqueTile(pos, k) => (9, ((pos.0 as u32) << 9) | k as u32),
        Effect::BurnPalenqueWood(pos) => (10, pos.0 as u32),
        Effect::FillChichen(pos) => (11, pos.0 as u32),
        Effect::Build(b) => (12, b.0 as u32),
        Effect::TakeMonument(m) => (13, m.0 as u32),
    };
    (tag << 20) | payload
}

/// Buffers `dominated_dedup` would otherwise allocate four times per call.
///
/// The allocator is 14.6% of a running search and generation is where most of
/// that comes from, so the working set of a pass that runs at every `Take` node
/// is worth keeping. Taken out of the cell rather than borrowed: a future
/// nested call then allocates its own instead of panicking on the borrow.
#[derive(Default)]
struct Scratch {
    keys: Vec<Key>,
    idx: Vec<u32>,
    keep: Vec<bool>,
    front: Vec<(usize, [i32; N_WEALTH])>,
}

thread_local! {
    static SCRATCH_CELL: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch::default());
}

struct ScratchSlot;
const SCRATCH: ScratchSlot = ScratchSlot;

impl ScratchSlot {
    #[inline]
    fn take(&self) -> Scratch {
        SCRATCH_CELL.with(|c| c.borrow_mut().take_inner())
    }
    #[inline]
    fn put(&self, s: Scratch) {
        SCRATCH_CELL.with(|c| {
            let mut slot = c.borrow_mut();
            if slot.keys.capacity() < s.keys.capacity() {
                *slot = s;
            }
        });
    }
}

impl Scratch {
    #[inline]
    fn take_inner(&mut self) -> Scratch {
        std::mem::take(self)
    }
}

