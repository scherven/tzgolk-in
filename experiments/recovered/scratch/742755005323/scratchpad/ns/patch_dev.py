from pathlib import Path
R = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
p = R / 'net_study.py'; s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''    def actions(self, rows: np.ndarray):
        """-> ids [B, L], mask, (features, row, col): Net.policy_logits' arguments."""
        f, row, col, L = self.legal.take(rows)
        ids = np.zeros((len(rows), L), np.int64)
        ids[row, col] = f
        mask = np.zeros((len(rows), L), bool)
        mask[row, col] = True
        t = lambda x: torch.from_numpy(x).to(self.dev)
        return t(ids), t(mask), (t(self.afeat.take(rows)[0]), t(row), t(col)), (row, col)
''', '''    def moves(self, rows: np.ndarray, r):
        """The legal moves of a batch, as places in the flat lists of all legal
        moves -> (place, row, col, longest). rows on the host = r on the device."""
        if not hasattr(self, "off_t"):
            t = lambda x: torch.from_numpy(x).to(self.dev)
            self.off_t, self.cnt_t = t(self.legal.off[:-1]), t(self.nlegal.astype(np.int64))
            self.legal_t, self.afeat_t = t(self.legal.flat.astype(np.int32)), t(self.afeat.flat)
        c, n = self.cnt_t[r], self.nlegal[rows]
        many = lambda x: torch.repeat_interleave(x, c, output_size=int(n.sum()))
        row = many(torch.arange(len(rows), device=self.dev))
        col = torch.arange(int(n.sum()), device=self.dev) - many(torch.cumsum(c, 0) - c)
        return many(self.off_t[r]) + col, row, col, int(n.max())

    def actions(self, rows: np.ndarray, r):
        """-> ids [B, L], mask, (features, row, col): Net.policy_logits'
        arguments; and the moves' places in the flat lists."""
        at, row, col, L = self.moves(rows, r)
        ids = torch.zeros(len(rows), L, dtype=torch.int64, device=self.dev).index_put((row, col), self.legal_t[at].long())
        mask = torch.zeros(len(rows), L, dtype=torch.bool, device=self.dev).index_put((row, col), torch.ones_like(row, dtype=torch.bool))
        return ids, mask, (self.afeat_t[at], row, col), at
''')
rep('''        ids, mask, act, (row, col) = g.actions(rows)
        l = F.log_softmax(net.policy_logits(z, ids, mask, act), 1)
''', '''        ids, mask, act, _ = g.actions(rows, r)
        l = F.log_softmax(net.policy_logits(z, ids, mask, act), 1)
''')
a = s.index('    def kl(self, g: Games, rows, z, teacher):\n'); b = s.index('class Mixed:')
s = s[:a] + '''    def logits(self, g: Games, rows, r, z):
        ids, mask, act, at = g.actions(rows, r)
        return self.net.policy_logits(z, ids, mask, act), mask, act, at


def kl_of(lg, mask, act, at, teacher):
    """KL(teacher || net) and whether both would play the same move, per row."""
    lp = F.log_softmax(lg, 1)
    t = torch.full(lp.shape, -1e9, device=lp.device).index_put((act[1], act[2]), teacher.on_dev[at])
    return (t.exp() * (t - lp).masked_fill(~mask, 0)).sum(1), lp.argmax(1) == t.argmax(1)


''' + s[b:]
rep('''            kl, ag = model.kl(g, rows, z, teacher)
''', '''            kl, ag = kl_of(*model.logits(g, rows, r, z), teacher)
''')
rep('''            g.extra["teacher"], g.extra["c08_p"] = Ragged(lp, g.nlegal.astype(np.int64)), p
''', '''            g.extra["teacher"], g.extra["c08_p"] = Ragged(lp, g.nlegal.astype(np.int64)), p
            g.extra["teacher"].on_dev = torch.from_numpy(lp).to(g.dev)
''')
rep('''            ids, mask, act, _ = tr.actions(rows)
''', '''            ids, mask, act, _ = tr.actions(rows, r)
''')
rep('''            loss = loss + model.kl(tr, rows, z, T_tr)[0].mean()
''', '''            loss = loss + kl_of(*model.logits(tr, rows, r, z), T_tr)[0].mean()
''')
rep('''            for k, v in model.state_dict().items():
                ema[k].lerp_(v, 1 - beta)
''', '''            torch._foreach_lerp_(list(ema.values()), [v for v in model.state_dict().values()], 1 - beta)
''')
p.write_text(s)

p = R / 'net_study_tokens.py'; s = p.read_text()
rep('''    t["pair"], t["pair_n"], t["pair_off"] = flat, cnt, off2[:-1]
''', '''    t["pair_n"] = cnt
    t["pair_n_t"], t["pair_off_t"] = torch.from_numpy(cnt).to(dev), torch.from_numpy(off2[:-1]).to(dev)
    t["pair_t"], t["moves"] = torch.from_numpy(flat).to(dev), np.concatenate([[0], np.cumsum(g.nlegal.astype(np.int64))])
''')
a = s.index('    def logits(self, g, rows, z):\n')
s = s[:a] + '''    def logits(self, g, rows, r, z):
        ids, mask, act, at = g.actions(rows, r)
        lg = self.net.policy_logits(z, ids, mask, act)
        if self.t["act"]:
            h, pad = self._tok
            B, T, d = h.shape
            t = load_tokens(g)
            # Every move's (object, target) pairs, flat; their number per batch
            # comes from the host, so nothing waits for the device.
            if "pairs_row" not in t:
                t["pairs_row"] = np.add.reduceat(t["pair_n"], t["moves"][:-1])
            total = int(t["pairs_row"][rows].sum())
            m = t["pair_n_t"][at]
            many = lambda x: torch.repeat_interleave(x, m, output_size=total)
            mv = many(torch.arange(len(at), device=z.device))
            pr = t["pair_t"][many(t["pair_off_t"][at]) + torch.arange(total, device=z.device) - many(torch.cumsum(m, 0) - m)].long()
            row = act[1][mv]
            table = torch.cat([h.reshape(B * T, d), self.who.weight])
            x = torch.where((pr[:, 0] >= 0) & (pr[:, 0] < T), row * T + pr[:, 0], B * T + 3)
            y = torch.where((pr[:, 1] >= 0) & (pr[:, 1] < T), row * T + pr[:, 1], B * T - 1 - pr[:, 1].clamp(-3, -1))
            u = self.p2(F.relu(self.p1(torch.cat([table[x], table[y]], 1))))
            u = torch.zeros(len(at), u.shape[1], device=u.device).index_add(0, mv, u)
            lg = lg + torch.zeros_like(lg).index_put((act[1], act[2]), (self.net.act_q(z)[act[1]] * u).sum(1))
        return lg, mask, act, at
'''
p.write_text(s)
