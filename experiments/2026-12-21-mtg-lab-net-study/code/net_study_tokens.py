# Copied verbatim from mtg/tools/net_study_tokens.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""The play net with a list of visible objects as input, for
mtg/tools/net_study.py (arrays: mtg/research/bridge2/EXTRAS.md; columns:
`TOK` in mtg/ai/src/extras.rs).

    token  t_i  = card(rules vector [+ free vector]) + state(26 numbers)
    layers      : self-attention between the objects, with learned biases for
                  "attached to" and "blocks" ("attn"), or no interaction at
                  all ("pool")
    stem   h    = the MLP's stem (dense bytes, optionally the card bags)
                  + the pooled tokens (sum and max per zone and side)
    then the MLP's own blocks and heads.
So at tok = {} the net is the MLP plus one more input, not another design.

CFG "tok" keys: kind attn|pool, d, layers, heads, ff, ids (free vector per
card), bags (keep the card-in-zone sums: "none", "lib" = my library only,
"all"), drop (in training, the share of objects whose card is hidden; their
state stays), dense (0: drop the dense bytes of the sorted creature slots), mask
(names of token columns to hide, for ablations), act (1: legal moves point at
the objects they are about: every (creature, what it attacks or blocks) pair
of an attack or block, else (the move's card, its first target)).
"""
import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

SLOTS = 14
N_F = 26
COL = dict(zone=0, mine=1, own=2, tapped=3, sick=4, power=5, tough=6, damage=7, plus=8, minus=9, other=10, loyalty=11, attacking=12,
           blocked=13, blocking=14, token=15, down=16, attached=17, blocks=18, types=19, kwa=20, kwb=21, mv=22, colours=23, stack=24, can=25)
FLAGS = [COL[k] for k in ("mine", "own", "tapped", "sick", "attacking", "blocked", "blocking", "token", "down", "can")]
NUMS = [(COL["power"], 4), (COL["tough"], 4), (COL["damage"], 3), (COL["plus"], 2), (COL["minus"], 2), (COL["other"], 3), (COL["loyalty"], 4), (COL["mv"], 4), (COL["stack"], 2)]
BITS = [(COL["types"], 7), (COL["kwa"], 7), (COL["kwb"], 7), (COL["colours"], 5)]
N_IN = 10 + len(FLAGS) + len(NUMS) + sum(b for _, b in BITS)
DEFAULT = dict(kind="attn", d=128, layers=2, heads=4, ff=2, ids=0, bags="lib", dense=1, mask=[], act=0, cap=96, drop=0.3)


def load_tokens(g):
    """The token arrays of a net_study.Games, on its device."""
    if "tok" in g.extra:
        return g.extra["tok"]
    n, tok, act, np_, pair = [], [], [], [], []
    for c, goff in g.src:
        gi = 0
        for s in sorted(c.glob("s[0-9]*")):
            cnt = np.fromfile(s / "tok.n.u16", np.uint16).astype(np.int64)
            game = np.fromfile(s / "game.u32", np.uint32).astype(np.int64)
            ng = len(np.fromfile(s / "gn.u8", np.uint8))
            keep = np.isin(game + gi + goff, g.games) if len(g.games) else np.zeros(len(game), bool)
            gi += ng
            if not keep.any():
                continue
            tok.append((s, None if keep.all() else np.flatnonzero(np.repeat(keep, cnt)), int(cnt[keep].sum())))
            nl = np.fromfile(s / "nlegal.u16", np.uint16).astype(np.int64)
            ac = np.fromfile(s / "tok.act.i8", np.int8).reshape(nl.sum(), -1)
            pn, pr = np.fromfile(s / "tok.npair.u8", np.uint8).astype(np.int64), np.fromfile(s / "tok.pair.i8", np.int8).reshape(-1, 2)
            if not keep.all():
                l = np.repeat(keep, nl)
                ac, pr, pn = ac[l], pr[np.repeat(l, pn)], pn[l]
            n.append(cnt[keep]); act.append(ac); np_.append(pn); pair.append(pr)
    n = np.concatenate(n)
    assert len(n) == g.n, f"{len(n)} token rows for {g.n} records"
    dev = g.dev
    off = np.concatenate([[0], np.cumsum(n)[:-1]])
    # Straight to the device, file by file: never two copies of everything.
    ids, f, o = torch.empty(int(n.sum()), dtype=torch.int16, device=dev), torch.empty((int(n.sum()), N_F), dtype=torch.int8, device=dev), 0
    for s, k, m in tok:
        a, b = np.fromfile(s / "tok.id.u16", np.uint16).astype(np.int16), np.memmap(s / "tok.f.i8", np.int8, "r").reshape(-1, N_F)
        ids[o:o + m] = torch.from_numpy(a if k is None else a[k]).to(dev)
        f[o:o + m] = torch.from_numpy(np.array(b) if k is None else b[k]).to(dev)
        o += m
    assert o == len(ids)
    t = {"n": n, "n_t": torch.from_numpy(n.astype(np.int32)).to(dev), "off": torch.from_numpy(off).to(dev),
         "id": ids, "f": f, "act": np.concatenate(act)}
    # One list of (object, target) pairs per legal move: a declaration's own
    # pairs, else (the move's object, its target).
    pn, pr, act = np.concatenate(np_), np.concatenate(pair), t["act"]
    cnt = np.maximum(pn, 1)
    off2 = np.concatenate([[0], np.cumsum(cnt)])
    flat = np.zeros((off2[-1], 2), np.int8)
    one = pn == 0
    flat[off2[:-1][one]] = act[one]
    flat[np.repeat(~one, cnt)] = pr
    t["pair_n"] = cnt
    t["pair_n_t"], t["pair_off_t"] = torch.from_numpy(cnt).to(dev), torch.from_numpy(off2[:-1]).to(dev)
    t["pair_t"], t["moves"] = torch.from_numpy(flat).to(dev), np.concatenate([[0], np.cumsum(g.nlegal.astype(np.int64))])
    g.extra["tok"] = t
    return t


class Layer(nn.Module):
    def __init__(self, d, heads, ff, n_rel):
        super().__init__()
        self.h, self.ln1, self.ln2 = heads, nn.LayerNorm(d), nn.LayerNorm(d)
        self.qkv, self.o = nn.Linear(d, 3 * d), nn.Linear(d, d)
        self.rel = nn.Parameter(torch.zeros(n_rel, heads))
        self.f1, self.f2 = nn.Linear(d, ff * d), nn.Linear(ff * d, d)
        nn.init.zeros_(self.o.weight); nn.init.zeros_(self.f2.weight)

    def forward(self, x, rel, pad):
        """x [B, T, d]; rel: n_rel [B, T, T] 0/1 floats; pad [B, T] True = empty."""
        B, T, d = x.shape
        q, k, v = self.qkv(self.ln1(x)).view(B, T, 3, self.h, d // self.h).permute(2, 0, 3, 1, 4)
        a = q @ k.transpose(-1, -2) / (d // self.h) ** 0.5
        for i, m in enumerate(rel):
            a = a + m[:, None] * self.rel[i][None, :, None, None]
        a = a.masked_fill(pad[:, None, None, :], -1e9).softmax(-1)
        x = x + self.o((a @ v).transpose(1, 2).reshape(B, T, d))
        return x + self.f2(F.relu(self.f1(self.ln2(x))))


class TokenModel(nn.Module):
    def __init__(self, cfg: dict, spec: dict, dev):
        super().__init__()
        from net_study import Net, entities
        t = self.t = {**DEFAULT, **cfg["tok"]}
        self.cfg, self.dev = cfg, dev
        self.net = Net(spec, width=cfg["width"], blocks=cfg["blocks"], head=cfg["head"], ids=cfg["inputs"] in ("full", "noent"))
        self.net.set_entities(entities(spec))
        d = t["d"]
        self.card = nn.Linear(self.net.ent_hidden, d)
        n_cards = spec["entity"]["n_rows"]
        self.free = nn.Embedding(n_cards, d) if t["ids"] else None
        if self.free is not None:
            nn.init.normal_(self.free.weight, std=0.02)
        self.state = nn.Linear(N_IN, d)
        self.unknown = nn.Parameter(torch.zeros(d))
        self.glob = nn.Linear(cfg["width"], d)  # what the dense bytes say, to every token
        self.layers = nn.ModuleList([Layer(d, t["heads"], t["ff"], 4) for _ in range(t["layers"])]) if t["kind"] == "attn" else None
        if t["kind"] == "pool":
            self.mlp = nn.ModuleList([nn.Sequential(nn.LayerNorm(d), nn.Linear(d, t["ff"] * d), nn.ReLU(), nn.Linear(t["ff"] * d, d)) for _ in range(t["layers"])])
        self.ln = nn.LayerNorm(d)
        self.pool = nn.Linear(2 * 10 * d, cfg["width"])
        if t["act"]:
            self.who = nn.Embedding(4, d)  # target: none, the mover, the opponent; and "no object"
            self.p1, self.p2 = nn.Linear(2 * d, 2 * d), nn.Linear(2 * d, self.net.head)
            nn.init.zeros_(self.p2.weight); nn.init.zeros_(self.p2.bias)
        keep = torch.ones(N_F)
        for m in t["mask"]:
            keep[COL[m]] = 0
        self.register_buffer("keep", keep, persistent=False)
        self.to(dev)
        self._tok = None

    def tokens(self, g, rows, r, stem, train):
        """-> token vectors [B, T, d] after the layers, their group (zone x
        side), and the padding mask."""
        k = load_tokens(g)
        T = int(min(k["n"][rows].max(), self.t["cap"]))
        n = k["n_t"][r].long()
        pos = torch.arange(max(T, 1), device=r.device)[None, :]
        pad = pos >= n[:, None]
        at = (k["off"][r][:, None] + pos).clamp(max=len(k["id"]) - 1)
        f = k["f"][at].float()
        f = torch.where(pad[..., None], 0.0, f)
        ids = torch.where(pad, 0, k["id"][at].long())
        zone, mine = f[..., 0].long(), f[..., 1].long()
        group = zone * 2 + mine
        host, foe = f[..., COL["attached"]], f[..., COL["blocks"]]
        f = f * self.keep
        x = [F.one_hot(group, 10).float(), f[..., FLAGS]]
        x += [f[..., [c]] / s for c, s in NUMS]
        for c, b in BITS:
            v = f[..., c].to(torch.int32)
            x.append(torch.stack([(v >> i) & 1 for i in range(b)], -1).float())
        table = self.card(self.net._enc_cache if self.net._enc_cache is not None else self.net._enc())
        if self.free is not None:
            table = table + self.free.weight
        card = table[ids]
        if train and self.t["drop"]:
            card = torch.where((torch.rand(ids.shape, device=ids.device) < self.t["drop"])[..., None], self.unknown, card)
        h = card + self.state(torch.cat(x, -1)) + self.glob(stem)[:, None, :]
        if self.layers is not None:
            idx = pos.float()[:, None, :]
            att, blk = host[:, :, None] == idx, foe[:, :, None] == idx
            off = self.t["mask"]
            rel = ([] if "attached" in off else [att, att.transpose(1, 2)]) + ([] if "blocks" in off else [blk, blk.transpose(1, 2)])
            rel = [m.float() for m in rel]
            for l in self.layers:
                h = l(h, rel, pad)
        else:
            for m in self.mlp:
                h = h + m(h)
        return self.ln(h), group, pad

    def order(self, g, perm, B, rng):
        """The epoch's order with batches of similar object counts (less padding)."""
        n, out = load_tokens(g)["n"], []
        for i in range(0, len(perm), 16 * B):
            p = perm[i:i + 16 * B]
            p = p[np.argsort(n[p], kind="stable")]
            b = [p[j:j + B] for j in range(0, len(p), B)]
            out += [b[j] for j in rng.permutation(len(b) - 1)] + b[-1:] if len(b) > 1 else b
        return np.concatenate(out)

    def z(self, g, rows, r, train):
        from net_study import bag, id_table
        net, c, t = self.net, self.cfg, self.t
        obs = g.o(rows).float() * net.obs_scale
        if not t["dense"]:
            obs = torch.cat([obs[:, :96], torch.zeros_like(obs[:, 96:432]), obs[:, 432:]], 1)
        s = net.stem(obs)
        net._enc_cache = None
        if t["bags"] != "none":
            T, ctx = id_table(net, c["inputs"])
            ids = g.ids[r]
            if t["bags"] == "lib":
                ids = torch.where(ids % SLOTS == 11, ids, torch.full_like(ids, net.n_sparse))
            s = s + bag(ids, net.n_sparse, c["iddrop"], c["libdrop"], train) @ T + ctx
        h, group, pad = self.tokens(g, rows, r, F.relu(s), train)
        self._tok = (h, pad)
        B, T, d = h.shape
        # Sum and max per (zone, side).
        hot = F.one_hot(group, 10).float() * (~pad)[..., None]
        tot = hot.transpose(1, 2) @ h  # [B, 10, d]
        has = hot.amax(1)  # [B, 10]
        mx = torch.stack([h.masked_fill((hot[..., [k]] == 0), -1e4).amax(1) for k in range(10)], 1) * has[..., None]
        v = F.relu(s + self.pool(torch.cat([tot * 0.2, mx.clamp(min=-1e3)], 2).reshape(B, -1)))
        for b in net.blocks:
            v = b(v) if not (c["hdrop"] and train) else v + b.fc2(F.dropout(F.relu(b.fc1(b.ln(v))), c["hdrop"]))
        return F.relu(net.ln_f(v))

    def logits(self, g, rows, r, z):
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
