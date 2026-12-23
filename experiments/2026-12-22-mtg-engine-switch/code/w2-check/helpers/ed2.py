p='my/src/bend.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("question(&mut s, me, &ids, rng);","question(&mut s, me, &near, rng);")
r("/// An action about any cards and players, whether it makes sense or not.\nfn action(ids: &[ObjectId], rng: &mut SmallRng) -> GameAction {",
"""/// An action about any cards and players, whether it makes sense or not. Damage goes only
/// to `solid` cards, those with a toughness: phase writes "None" for others, a view 0.
fn action(ids: &[ObjectId], solid: &[ObjectId], rng: &mut SmallRng) -> GameAction {""")
r("few(rng).into_iter().map(|x| (x, pick","few(rng).into_iter().filter(|x| solid.contains(x)).map(|x| (x, pick")
r("            candidates = (0..pick","            let solid: Vec<ObjectId> = near.iter().copied().filter(|x| s.objects.get(x).is_some_and(|o| o.toughness(Reader::Outside).is_some())).collect();\n            candidates = (0..pick")
r("of(action(&ids, rng))","of(action(&ids, &solid, rng))")
open(p,'w').write(s)
p='my/src/check_encoder.rs'; s=open(p).read()
r("loyalty.retain(|x, _| walkers(p).contains(x));","loyalty.retain(|x, n| *n > 0 && walkers(p).contains(x));")
open(p,'w').write(s)
