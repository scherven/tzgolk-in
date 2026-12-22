from pathlib import Path
R = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools')
p = R / 'net_study.py'
s = p.read_text()


def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)


rep('''boot=[], tok={}, aug=0.0)''', '''boot=[], tok={}, aug=0.0, facts=0)''')
rep('''        super().__init__()
        self.cfg = cfg
        self.net = Net(spec, width=cfg["width"]''', '''        super().__init__()
        self.cfg = cfg
        if cfg["facts"]:  # moves of combat decisions also say what the fight would do
            from net_study_combat import N_FACTS
            spec = {**spec, "d_action": spec["d_action"] + N_FACTS, "action_scale": list(spec["action_scale"]) + [1.0] * N_FACTS}
        self.net = Net(spec, width=cfg["width"]''')
rep('''                getattr(self.net, m).reset_parameters()
        self.net.to(dev)
''', '''                getattr(self.net, m).reset_parameters()
            if cfg["task"] == "adv":  # its policy head starts from "no move is better"
                for m in (self.net.policy, self.net.act_q):
                    torch.nn.init.zeros_(m.weight)
                    torch.nn.init.zeros_(m.bias)
        self.net.to(dev)
''')
rep('''    def logits(self, g: Games, rows, r, z):
        ids, mask, act, at = g.actions(rows, r)
''', '''    def logits(self, g: Games, rows, r, z):
        ids, mask, act, at = g.actions(rows, r)
        if self.cfg["facts"]:
            from net_study_combat import fact_table
            where, table = fact_table(g)
            act = (torch.cat([act[0].float(), table[where[at]]], 1), act[1], act[2])
''')
p.write_text(s)

p = R / 'net_study_combat.py'
s = p.read_text()
rep('''def chunks():
''', '''N_FACTS = 2 + sum(map(len, BLOCK_FACTS.values())) + sum(map(len, ATTACK_FACTS.values()))


def fact_table(g):
    """The facts of every legal move of a net_study.Games, for its nets
    (config facts=1) -> (row of each move in the table, table on the device);
    row 0 = no facts (every decision but attacks and blocks)."""
    if "facts" not in g.extra:
        nb, na = (sum(map(len, F.values())) for F in (BLOCK_FACTS, ATTACK_FACTS))
        where, rows, at = np.zeros(len(g.legal.flat), np.int32), [np.zeros((1, N_FACTS), np.float32)], 1
        for c, goff in g.src:
            d = np.load(DIR / f"{'hold' if 'hold' in str(c) else 'sp'}-{c.name}.npz")
            first = g.legal.off[np.searchsorted(g.game, goff)]
            assert (g.game == goff + 999).any(), "whole chunks only"
            for kind, lo, n in (("block", 2, nb), ("attack", 2 + nb, na)):
                m = np.zeros((len(d[kind + "_mv"]), N_FACTS), np.float32)
                m[:, :2], m[:, lo:lo + n] = d[kind + "_total"], d[kind + "_facts"]
                i = first + d[kind + "_mv"]
                assert (g.afeat.flat[i, 5 if kind == "block" else 4] | (d[kind + "_npair"] == 0)).all()
                where[i] = at + np.arange(len(m))
                rows.append(m)
                at += len(m)
        T = np.concatenate(rows)
        T /= np.maximum(np.sqrt((T.astype(np.float64) ** 2).sum(0) / np.maximum((T != 0).sum(0), 1)), 1e-6)
        g.extra["facts"] = torch.from_numpy(where).to(g.dev), torch.from_numpy(T.astype(np.float32)).to(g.dev)
    return g.extra["facts"]


def chunks():
''')
p.write_text(s)
