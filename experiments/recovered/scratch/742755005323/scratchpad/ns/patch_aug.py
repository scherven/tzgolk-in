from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py'); s = p.read_text()
def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
rep('''sched="const", lam=0.0, boot=[], tok={})''', '''sched="const", lam=0.0, boot=[], tok={}, aug=0.0)''')
rep('''def make(cfg: dict, spec: dict, dev):
''', '''class Mixed:
    """A batch in which a share of the states is half one real state, half
    another: the teacher can say what it would do there too, so a student
    learns its function and not only its answers on the games at hand
    (Beyer et al. 2022, "A good teacher is patient and consistent")."""
    BLOCKS = [(0, 48), (48, 72), (72, 96)] + [(96 + 14 * k, 110 + 14 * k) for k in range(24)] + [(432, 448)]

    def __init__(self, g: Games, r, share: float, pad: int):
        obs, ids, B, dev = g.obs[r], g.ids[r], len(r), r.device
        self.other = torch.randperm(B, device=dev)
        keep = torch.where(torch.rand(B, 1, device=dev) < share, torch.rand(B, 1, device=dev), 1.0)  # how much of the own state stays
        w = torch.zeros(B, obs.shape[1], dtype=torch.bool, device=dev)
        own = torch.rand(B, len(self.BLOCKS), device=dev) < keep
        for k, (a, b) in enumerate(self.BLOCKS):
            w[:, a:b] = own[:, [k]]
        self.obs = torch.where(w, obs, obs[self.other])
        u = torch.rand(ids.shape, device=dev)
        empty = torch.full_like(ids, pad)
        self.ids = torch.cat([torch.where(u < keep, ids, empty), torch.where(u >= keep[self.other], empty, empty)
                              if share == 0 else torch.where(torch.rand(ids.shape, device=dev) < keep, empty, ids[self.other])], 1)
        self.extra = {}


def make(cfg: dict, spec: dict, dev):
''')
rep('''        if cfg["freeze"]:
            with torch.no_grad():
                z = model.z(tr, rows, r, True)
        else:
            z = model.z(tr, rows, r, True)
''', '''        if cfg["aug"]:
            mixed, at = Mixed(tr, r, cfg["aug"], st.spec["n_sparse"]), torch.arange(len(r), device=st.dev)
            z = model.z(mixed, rows, at, True)
        elif cfg["freeze"]:
            with torch.no_grad():
                z = model.z(tr, rows, r, True)
        else:
            z = model.z(tr, rows, r, True)
''')
rep('''        if pol:
            loss = loss + model.kl(tr, rows, z, T_tr)[0].mean()
''', '''        if cfg["aug"]:
            ids, mask, act, _ = tr.actions(rows)
            with torch.no_grad():
                tl = F.log_softmax(st.teacher_net.policy_logits(trunk(st.teacher_net, mixed.obs, mixed.ids, "full"), ids, mask, act), 1)
            sl = F.log_softmax(model.net.policy_logits(z, ids, mask, act), 1)
            loss = loss + (tl.exp() * (tl - sl).masked_fill(~mask, 0)).sum(1).mean()
        elif pol:
            loss = loss + model.kl(tr, rows, z, T_tr)[0].mean()
''')
# simpler, correct id mixing
a = s.index("        u = torch.rand(ids.shape, device=dev)\n"); b = s.index("        self.extra = {}\n\n\ndef make(")
s = s[:a] + '''        empty = torch.full_like(ids, pad)
        self.ids = torch.cat([torch.where(torch.rand(ids.shape, device=dev) < keep, ids, empty),
                              torch.where(torch.rand(ids.shape, device=dev) < keep, empty, ids[self.other])], 1)
''' + s[b:]
rep('''    model = make(cfg, st.spec, st.dev)
    aux = None
''', '''    assert not cfg["aug"] or (cfg["task"] == "distil" and cfg["arch"] == "mlp")
    model = make(cfg, st.spec, st.dev)
    aux = None
''')
p.write_text(s)
