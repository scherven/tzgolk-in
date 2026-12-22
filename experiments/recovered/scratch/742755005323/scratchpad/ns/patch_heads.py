from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py')
s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''    head = lambda n: n.startswith(("net.value1", "net.value2", "aux."))
''', '''    heads = ("net.value1", "net.value2", "aux.") + (("net.policy", "net.act_q", "net.act1", "net.act2", "net.ent_act") if adv else ())
    head = lambda n: n.startswith(heads)
''')
p.write_text(s)
