from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study_combat.py')
s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''    parts = inputs(kind, which)
''', '''    which, *opts = which.split("@")
    parts = inputs(kind, which)
''')
rep('''    net = Judge(tr.obs.shape[1], X.shape[1], scale).to(dev)
''', '''    net = Judge(tr.obs.shape[1], X.shape[1], scale, **(dict(width=512, blocks=6, head=512) if "big" in opts else {})).to(dev)
''')
rep('''    total = max(600, 12 * per)
    every = max(25, per // 2)
''', '''    total = max(600, 12 * per) * (6 if "long" in opts else 1)
    every = max(25, per // 2) * (3 if "long" in opts else 1)
''')
rep('''        todo += [("+" + g, 18000, s) for g in groups''', '''        todo += [(w, 18000, s) for w in ("+raw@long", "+facts@long", "+raw@big", "+raw@big@long") for s in range(2)]
        todo += [("+" + g, 18000, s) for g in groups''')
rep('''  +GROUP  one group of facts only
''', '''  +GROUP  one group of facts only; +no-GROUP all facts but one group
  @long   six times the training steps; @big 512 wide, 6 blocks (else 256, 2)
''')
p.write_text(s)
