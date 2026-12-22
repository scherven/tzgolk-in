from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study_tokens.py'); s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''(names of token columns to hide, for ablations), act (1: legal moves point at
the objects they are about).
''', '''(names of token columns to hide, for ablations), act (1: legal moves point at
the objects they are about: every (creature, what it attacks or blocks) pair
of an attack or block, else (the move's card, its first target)).
''')
rep('''    n, ids, f, act = [], [], [], []
''', '''    n, ids, f, act, np_, pair = [], [], [], [], [], []
''')
rep('''            ac = np.fromfile(s / "tok.act.i8", np.int8).reshape(nl.sum(), -1)
            if not keep.all():
                t = np.repeat(keep, cnt)
                a, b, ac = a[t], b[t], ac[np.repeat(keep, nl)]
            n.append(cnt[keep]); ids.append(a); f.append(b); act.append(ac)
''', '''            ac = np.fromfile(s / "tok.act.i8", np.int8).reshape(nl.sum(), -1)
            pn, pr = np.fromfile(s / "tok.npair.u8", np.uint8).astype(np.int64), np.fromfile(s / "tok.pair.i8", np.int8).reshape(-1, 2)
            if not keep.all():
                t, l = np.repeat(keep, cnt), np.repeat(keep, nl)
                a, b, ac, pr, pn = a[t], b[t], ac[l], pr[np.repeat(l, pn)], pn[l]
            n.append(cnt[keep]); ids.append(a); f.append(b); act.append(ac); np_.append(pn); pair.append(pr)
''')
rep('''"f": torch.from_numpy(np.concatenate(f)).to(dev), "act": np.concatenate(act)}
''', '''"f": torch.from_numpy(np.concatenate(f)).to(dev), "act": np.concatenate(act)}
    # One list of (object, target) pairs per legal move: a declaration's own
    # pairs, else (the move's object, its target).
    pn, pr, act = np.concatenate(np_), np.concatenate(pair), t["act"]
    cnt = np.maximum(pn, 1)
    off2 = np.concatenate([[0], np.cumsum(cnt)])
    flat = np.zeros((off2[-1], 2), np.int8)
    one = pn == 0
    flat[off2[:-1][one]] = act[one]
    flat[np.repeat(~one, cnt)] = pr
    t["pair"], t["pair_n"], t["pair_off"] = flat, cnt, off2[:-1]
''')
rep('''            H = self.net.head
            self.p1, self.p2 = nn.Linear(d, H), nn.Linear(d, H)
            nn.init.zeros_(self.p1.weight); nn.init.zeros_(self.p2.weight)
''', '''            self.who = nn.Embedding(4, d)  # target: none, the mover, the opponent; and "no object"
            self.p1, self.p2 = nn.Linear(2 * d, 2 * d), nn.Linear(2 * d, self.net.head)
            nn.init.zeros_(self.p2.weight); nn.init.zeros_(self.p2.bias)
''')
a = s.index('        if self.t["act"]:\n            h, pad = self._tok'); b = s.index('        return lg, mask, act\n')
s = s[:a] + '''        if self.t["act"]:
            h, pad = self._tok
            B, T, d = h.shape
            t = load_tokens(g)
            c = g.legal.count[rows]
            at = np.repeat(g.legal.off[rows] - (np.cumsum(c) - c), c) + np.arange(c.sum())  # the moves, flat
            m = t["pair_n"][at]
            pt = np.repeat(t["pair_off"][at] - (np.cumsum(m) - m), m) + np.arange(m.sum())  # their pairs, flat
            pr = torch.from_numpy(t["pair"][pt].astype(np.int64)).to(z.device)
            mv = torch.from_numpy(np.repeat(np.arange(len(at)), m)).to(z.device)
            row = act[1][mv]
            table = torch.cat([h.reshape(B * T, d), self.who.weight])
            x = torch.where((pr[:, 0] >= 0) & (pr[:, 0] < T), row * T + pr[:, 0], B * T + 3)
            y = torch.where((pr[:, 1] >= 0) & (pr[:, 1] < T), row * T + pr[:, 1], B * T - 1 - pr[:, 1].clamp(-3, -1))
            u = self.p2(F.relu(self.p1(torch.cat([table[x], table[y]], 1))))
            u = torch.zeros(len(at), u.shape[1], device=u.device).index_add(0, mv, u)
            lg = lg + torch.zeros_like(lg).index_put((act[1], act[2]), (self.net.act_q(z)[act[1]] * u).sum(1))
''' + s[b:]
p.write_text(s)
