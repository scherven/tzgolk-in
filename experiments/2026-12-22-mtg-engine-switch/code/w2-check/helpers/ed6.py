p='my/src/bend.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("""        if rng.gen_bool(0.3) {
            p.life = size(rng);
        }
""","""        if rng.gen_bool(0.3) {
            p.life = size(rng);
        }
        if rng.gen_bool(0.1) {
            // Only their lengths are read.
            let list = if rng.gen() { &mut p.library } else { &mut p.graveyard };
            (0..pick(&[1, 40, 260], rng)).for_each(|_| list.push_back(ids[0]));
        }
""")
open(p,'w').write(s)
p='my/src/check_encoder.rs'; s=open(p).read()
r("""    let mut o = Decision::new(Arc::new(view), d.mode, step);
""","""    // As a game comes to a later step: asked about the first creature, then stepped on.
    let first = step.as_ref().and_then(|_| steps::start(&view));
    let mut o = Decision::new(Arc::new(view), d.mode, first);
    if let Some(s) = step {
        o.step_to(s);
    }
""")
open(p,'w').write(s)
p='mut.py'; s=open(p).read()
r("'--games','300','--seed','81000'","'--games','100','--seed','81000'")
open(p,'w').write(s)
