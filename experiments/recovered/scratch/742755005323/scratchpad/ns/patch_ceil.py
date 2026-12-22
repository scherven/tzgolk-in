from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py'); s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''def cmd_export(a):
''', '''def cmd_ceiling(a):
    """How much of the result is knowable, and how much of that each net knows.

    q = mean result (-1..1) of n playouts from a decision; t = its true mean.
    Var(t) = Var(q) - E[(1 - q^2) / (n - 1)]: the explained variance a perfect
    value would reach (for someone who knows the opponent's remaining cards
    but not their order: the playouts deal those out again). For a net's value
    v: E[(v - t)^2] = E[(v - q)^2] - E[(1 - q^2) / (n - 1)]."""
    P = Paired("roll")
    r, q = P.t["roll_rows"], P.t["roll_q"].astype(np.float64)
    noise = (1 - q ** 2) / (ROLL_SIMS - 1)
    y = P.t["y"][r].astype(np.float64)
    m = lambda x: P.mean(x, r)
    fmt = lambda vb, f="{:.3f}": f.format(vb[0]) + " [" + ", ".join(f.format(x) for x in ci(vb[1])) + "]"
    (q1, bq1), (q2, bq2), (nz, bnz), (yq, byq), (y1, by1) = m(q), m(q * q), m(noise), m(y * q), m(y)
    know, bknow = q2 - q1 ** 2 - nz, bq2 - bq1 ** 2 - bnz
    print(f"{len(r)} decisions with playouts in {len(np.unique(P.g[r]))} games")
    print("knowable share of the result, Var(true mean)      ", fmt((know, bknow)))
    cov, bcov = yq - y1 * q1, byq - by1 * bq1
    print("the same from the games' own results, Cov(y, q)^2/Var ", fmt((cov ** 2 / know, bcov ** 2 / bknow)))
    for n in a.names or [f.stem for f in sorted(P.dir.glob("*.npz"))]:
        v = 2 * P.load(n)["p"][r].astype(np.float64) - 1
        (e2, be2), (e1, be1) = m((v - q) ** 2), m(v - q)
        mse, bmse = e2 - nz - e1 ** 2, be2 - bnz - be1 ** 2
        ev = P.stat(n, "ev")
        print(f"{n:28s} EV on results {fmt(ev)}   share of the knowable {fmt((1 - mse / know, 1 - bmse / bknow))}   rms error in P(win) {np.sqrt(max(mse, 0)) / 2:.3f}")


def cmd_export(a):
''')
rep('''    t = sub.add_parser("table");''', '''    g = sub.add_parser("ceiling"); g.add_argument("names", nargs="*")
    t = sub.add_parser("table");''')
rep('''"compare": cmd_compare, "table"''', '''"compare": cmd_compare, "ceiling": cmd_ceiling, "table"''')
rep('''       python3.12 mtg/tools/net_study.py compare REF NAME... (paired by game)
''', '''       python3.12 mtg/tools/net_study.py compare REF NAME... (paired by game)
       python3.12 mtg/tools/net_study.py ceiling [NAME...]   (needs `roll`)
''')
p.write_text(s)
