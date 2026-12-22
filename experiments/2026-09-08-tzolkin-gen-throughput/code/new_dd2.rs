// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a4ed4fe3d8833e5fe.jsonl
// line 318, 2026-09-08T05:19:01.574Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/gen/new_dd2.rs
// (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
pub fn dominated_dedup(mut v: Vec<Choice>) -> Vec<Choice> {
    // SCRATCH: measurement switch, delete with src/bin/movestats.rs.
    if !pruning_on() {
        return dedup(v);
    }
    // One element cannot dominate anything and is already in order.
    let n = v.len();
    if n < 2 {
        return v;
    }
    // SCRATCH: measurement switch, delete with src/bin/movestats.rs.
    let wide = wide_pruning_on();

    // Summarise every choice once instead of re-deriving the key inside a
    // comparator. The old shape spent 21% of all generation time in
    // `Iterator::cmp_by`, comparing two filtered effect iterators O(n log n)
    // times per list, and another 15% in the comparator that drove it; the
    // summary is one linear pass and the sort then compares two `u64`s.
    //
    // The median list reaching here holds six choices, so the short path is
    // most of the calls and it stays on the stack: reaching the shared buffers
    // costs a thread-local lookup and three `resize`s, which is more than
    // sweeping six elements.
    const SMALL: usize = 16;
    if n <= SMALL {
        let mut keys = [Key::default(); SMALL];
        let mut idx = [0u32; SMALL];
        let mut keep = [false; SMALL];
        for i in 0..n {
            keys[i] = Key::of(&v[i], wide);
            idx[i] = i as u32;
        }
        idx[..n].sort_unstable_by(|&a, &b| Key::order(&keys[a as usize], &keys[b as usize]));
        sweep(&v, &keys, &idx[..n], &mut keep[..n], wide);
        return compact(v, &keep[..n]);
    }

    SCRATCH_CELL.with(|cell| {
        // `try_borrow_mut` rather than `borrow_mut`: nothing nests today --
        // `raw_at` finishes before `dominated_dedup` starts -- and a future
        // nesting should allocate its own buffers, not abort the process.
        match cell.try_borrow_mut() {
            Ok(mut s) => dominated_dedup_in(v, wide, &mut s),
            Err(_) => dominated_dedup_in(v, wide, &mut Scratch::default()),
        }
    })
}

fn dominated_dedup_in(mut v: Vec<Choice>, wide: bool, s: &mut Scratch) -> Vec<Choice> {
    let n = v.len();
    s.keys.clear();
    s.keys.extend(v.iter().map(|c| Key::of(c, wide)));
    s.idx.clear();
    s.idx.extend(0..n as u32);
    let keys = &s.keys;
    s.idx
        .sort_unstable_by(|&a, &b| Key::order(&keys[a as usize], &keys[b as usize]));
    s.keep.clear();
    s.keep.resize(n, false);
    sweep(&v, &s.keys, &s.idx, &mut s.keep, wide);
    v = compact(v, &s.keep);
    v
}

/// Keep the Pareto front of each group, marking survivors in `keep`.
///
/// `idx` is in `Key::order`, so a dominator is always reached before anything
/// it beats and one forward pass is enough.
fn sweep(v: &[Choice], keys: &[Key], idx: &[u32], keep: &mut [bool], wide: bool) {
    // Inline capacity for the front: a group whose Pareto front is wider than
    // this is rare enough that the spill is cheaper than reserving for it.
    let mut front: smallvec::SmallVec<[(u32, [i32; N_WEALTH]); 12]> = smallvec::SmallVec::new();
    let mut i = 0usize;
    while i < idx.len() {
        let g = keys[idx[i] as usize].group;
        let mut j = i + 1;
        while j < idx.len() && keys[idx[j] as usize].group == g {
            j += 1;
        }
        // A group of one has nothing to compare against, which is the common
        // case once the list is any width at all.
        if j == i + 1 {
            keep[idx[i] as usize] = true;
            i = j;
            continue;
        }
        front.clear();
        for s in &idx[i..j] {
            let r = *s as usize;
            let w = keys[r].w;
            // `group` is a 64-bit digest, so a collision would put two genuinely
            // different actions in one group and could drop a legal move.
            // Confirming the real key before a prune fires -- and only then,
            // which over 27M edges is a few compares per list rather than
            // n log n -- makes the digest an accelerator and never the rule.
            let mut dominated = false;
            for (f, fw) in front.iter_mut() {
                if !(0..N_WEALTH).all(|k| fw[k] >= w[k])
                    || !same_group(&v[*f as usize], &v[r], wide)
                {
                    continue;
                }
                // Equal vectors count as dominated: identical key and identical
                // net means an identical position, so one spelling stands for
                // all of them, which collapses pairs plain `dedup` misses --
                // the mirror's `-1 corn, +3 corn` against a bare `+2 corn`.
                //
                // Which spelling is settled here rather than in the sort. Two
                // choices can only dominate each other when their nets are
                // equal (a dominator's total is at least the dominated one's,
                // and the sweep runs in total order), so the lexicographic
                // tie-break the comparator used to carry was doing work for
                // exactly this case -- and paying a `Choice` compare on every
                // one of the n log n sort steps to do it.
                if *fw == w && v[r] < v[*f as usize] {
                    keep[*f as usize] = false;
                    keep[r] = true;
                    *f = r as u32;
                }
                dominated = true;
                break;
            }
            if dominated {
                continue;
            }
            front.push((r as u32, w));
            keep[r] = true;
        }
        i = j;
    }
}

/// Drop the marked choices and put the rest back into `Choice` order -- what
/// every other generator returns, and what makes the traversal order of
/// `legal_moves` stable.
fn compact(mut v: Vec<Choice>, keep: &[bool]) -> Vec<Choice> {
    let mut w = 0usize;
    for r in 0..v.len() {
        if keep[r] {
            v.swap(w, r);
            w += 1;
        }
    }
    v.truncate(w);
    v.sort_unstable();
    v
}
