// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a4ed4fe3d8833e5fe.jsonl
// line 329, 2026-09-08T05:38:37.567Z (UTC); written by heredoc to $SC/v7_dd.rs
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
    //
    // Deliberately one straight-line body rather than a `sweep` helper and a
    // stack-array path for short lists: both were tried and both measured
    // slower (12.57 s against 12.67 and 12.87, four interleaved rounds), so
    // the shared buffers are already cheaper than anything that avoids them.
    let mut scratch = SCRATCH.take();
    let keys = &mut scratch.keys;
    keys.clear();
    keys.extend(v.iter().map(|c| Key::of(c, wide)));

    let idx = &mut scratch.idx;
    idx.clear();
    idx.extend(0..v.len() as u32);
    // Group, then total wealth moved descending: a dominator moves at least as
    // much on every axis and so also in total, which puts every dominator ahead
    // of everything it beats and turns the Pareto front into one forward pass.
    idx.sort_unstable_by(|&a, &b| {
        let (ka, kb) = (&keys[a as usize], &keys[b as usize]);
        ka.group.cmp(&kb.group).then_with(|| kb.sum.cmp(&ka.sum))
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
            // `group` is a 64-bit digest, so a collision would put two genuinely
            // different actions in one group and could drop a legal move.
            // Confirming the real key before a prune fires -- and only then,
            // which over 27M edges is a few compares per list rather than
            // n log n -- makes the digest an accelerator and never the rule.
            let mut dominated = false;
            for (f, fw) in front.iter_mut() {
                if !(0..N_WEALTH).all(|k| fw[k] >= w[k]) || !same_group(&v[*f], &v[r], wide) {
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
                if *fw == w && v[r] < v[*f] {
                    keep[*f] = false;
                    keep[r] = true;
                    *f = r;
                }
                dominated = true;
                break;
            }
            if dominated {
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

