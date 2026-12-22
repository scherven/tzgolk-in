from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py')
s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''        self.cfg = cfg
        if cfg["facts"]:''', '''        self.cfg, spec0 = cfg, spec
        if cfg["facts"]:''')
rep('''else Path(cfg["init"]), spec, "cpu").state_dict()''', '''else Path(cfg["init"]), spec0, "cpu").state_dict()''')
p.write_text(s)
