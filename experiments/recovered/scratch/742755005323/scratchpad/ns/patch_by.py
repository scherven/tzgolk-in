from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py')
s = p.read_text()


def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)


rep('''def cmd_ceiling(a):
''', '''def cmd_where(a):
    """Where one net's value is better than another's: by game turn and by
    kind of decision."""
    P = Paired(a.where)
    kinds = load_spec()["kind_names"]
    cuts = [("turn %d-%d" % (lo, hi - 1), (P.t["turn"] >= lo) & (P.t["turn"] < hi)) for lo, hi in ((0, 3), (3, 6), (6, 9), (9, 13), (13, 256))]
    cuts += [(k, P.t["kind"] == i) for i, k in enumerate(kinds)]
    print(f"EV of each net, and the log-loss of NAME - {a.ref} with its 95% interval")
    for label, m in cuts:
        rows = np.flatnonzero(m)
        ref, rb = P.stat(a.ref, "ll", rows)
        out = [f"{label:12s} {len(rows) / len(m):5.1%}  {a.ref} {P.stat(a.ref, 'ev', rows)[0]:.3f}"]
        for n in a.names:
            v, b = P.stat(n, "ll", rows)
            lo, hi = ci(b - rb)
            out.append(f"{n} {P.stat(n, 'ev', rows)[0]:.3f} ({v - ref:+.4f} [{lo:+.4f}, {hi:+.4f}])")
        print("  ".join(out))


def cmd_ceiling(a):
''')
rep('''    g = sub.add_parser("ceiling"); g.add_argument("names", nargs="*")
''', '''    g = sub.add_parser("ceiling"); g.add_argument("names", nargs="*")
    w = sub.add_parser("where"); w.add_argument("ref"); w.add_argument("names", nargs="+"); w.add_argument("--where", default="test", choices=["test", "roll"])
''')
rep('''"ceiling": cmd_ceiling, "table"''', '''"ceiling": cmd_ceiling, "where": cmd_where, "table"''')
rep('''       python3.12 mtg/tools/net_study.py ceiling [NAME...]   (needs `roll`)
''', '''       python3.12 mtg/tools/net_study.py where REF NAME...   (by turn and kind)
       python3.12 mtg/tools/net_study.py ceiling [NAME...]   (needs `roll`)
''')
p.write_text(s)
