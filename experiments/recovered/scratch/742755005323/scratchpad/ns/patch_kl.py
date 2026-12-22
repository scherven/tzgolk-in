from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study_adv.py')
s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''        i, w = (0, np.sqrt(kl / ks[0])) if kl <= ks[0] else (len(ks) - 1, 1.0)
''', '''        i = 0 if kl <= ks[0] else len(ks) - 1  # outside the saved steps: scale the nearest one
        w = np.sqrt(kl / ks[i])
''')
rep('''    c08 is `kl` (between the saved step sizes, gains and KL are interpolated)."""''', '''    c08 is `kl` (between the saved step sizes, gains and KL are interpolated)."""''') if False else None
rep('''"  (largest saved step, KL below the target)" if short else ""''', '''"  (scaled up from the largest saved step)" if short else ""''')
p.write_text(s)
