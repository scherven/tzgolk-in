from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study_tokens.py'); s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('mask=[], act=0, cap=96)', 'mask=[], act=0, cap=96, drop=0.3)')
rep('''"all"), dense (0:''', '''"all"), drop (in training, the share of objects whose card is hidden; their
state stays), dense (0:''')
rep('''        self.state = nn.Linear(N_IN, d)
''', '''        self.state = nn.Linear(N_IN, d)
        self.unknown = nn.Parameter(torch.zeros(d))
''')
rep('''    def tokens(self, g, rows, r, stem):
''', '''    def tokens(self, g, rows, r, stem, train):
''')
rep('''        h = table[ids] + self.state(torch.cat(x, -1)) + self.glob(stem)[:, None, :]
''', '''        card = table[ids]
        if train and self.t["drop"]:
            card = torch.where((torch.rand(ids.shape, device=ids.device) < self.t["drop"])[..., None], self.unknown, card)
        h = card + self.state(torch.cat(x, -1)) + self.glob(stem)[:, None, :]
''')
rep('''self.tokens(g, rows, r, F.relu(s))''', '''self.tokens(g, rows, r, F.relu(s), train)''')
p.write_text(s)
