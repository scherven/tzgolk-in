p='my/src/bend.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("""        if rng.gen_bool(0.3) {
            question(""","""        let another = rng.gen_bool(0.3);
        if another {
            question(""")
r("        if rng.gen_bool(0.5) {\n            let of","        if another || rng.gen_bool(0.5) {\n            let of")
open(p,'w').write(s)
p='my/src/check_encoder.rs'; s=open(p).read()
r("""        if ours.advice == d.advice && ours.ids == d.ids {
            self.judged += 1;
        } else if g.refused > 0 {
            self.refused += 1;
        } else {""","""        let more = |i: usize| ours.ids[i] != d.ids[i] && d.ids[i] == u16::MAX && verdict.struck.iter().all(|s| s.0 != i);
        if ours.advice == d.advice && ours.ids == d.ids {
            self.judged += 1;
        } else if ours.advice == d.advice && (0..d.ids.len()).all(|i| ours.ids[i] == d.ids[i] || more(i)) {
            self.refused += 1;
        } else {""")
r("    /// Those on which it didn't, since the engine had refused an option meanwhile.","    /// Those in which an option was gone besides: refused by the engine, or a cast taken\n    /// back before (`CastGuard`), which the game takes off, not the floor.")
open(p,'w').write(s)
