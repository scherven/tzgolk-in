"""The network (PyTorch). Game-agnostic: every size comes from the game's spec.

    x      = obs * obs_scale                    (d_obs)
    h      = relu(stem(x) + Σ sparse[id])       (sum only if the spec has n_sparse)
    block  : h = h + fc2(relu(fc1(LN(h))))      (x blocks)
    z      = relu(ln_f(h))                      the shared trunk
    policy = policy(z)                          n_actions logits (masked to legal)
           + act_q(z) · act2(relu(act1(f * action_scale)))
                                                per legal action with features f
                                                (only if the spec has d_action)
    value  = value2(relu(value1(z)))            public value: final score / scale
                                                per seat relative to the mover
    critic = critic2(relu(critic1([z, hid])))   same target, also sees hidden info
                                                (hid = relu(hid_stem(hidden)
                                                + Σ hsparse[id]));
                                                training only, never the policy
    aux    = aux2(relu(aux1(z)))                per seat x aux target / scale

Entities (only if the spec has "entity"; see selfplay/src/game.rs Entities):
a table T of entity descriptions (e.g. one row per card from its rules),
set with `set_entities`. enc = relu(ent1(T)) per row; sparse id (row, slot)
adds ent_out(enc)[slot]; every state adds ent_ctx(enc[context_row]) to the
stem; an action whose id names a row adds ent_act(enc[row]) inside act1.
`ids=False` drops the free per-id vectors (sparse ids and the policy's id
logits), so the net reads entities only through T and transfers to tables it
never saw.

Inputs a game appended since a net was trained (table columns, dense bytes,
action features) load with zero weights: `load_state_dict` pads them, as
`Net::load` in Rust does. `mode` is how the game asks this net for its
decisions (`Game::set_mode` in selfplay/src/game.rs); it goes into every file.

With `residual`, value and critic predict the remainder over the game's
baseline (an exact "score if the era ended now"), which is added back.
With `lead`, the critic also predicts each seat's lead: its score minus the
best other seat's (`ppo.py --target lead`); critic then returns [B, 2P].

Rust (`selfplay/src/nn.rs`) implements stem..value with the same tensor
names; `export()` writes exactly those.
"""

from __future__ import annotations

import os
from pathlib import Path

import torch
import torch.nn as nn
import torch.nn.functional as F

FORMAT = "selfplay-mlp"


def entity_table(bin_path, out: Path, spec: dict):
    """The game's entity rows (`BIN entities OUT`), or None if it has none."""
    if "entity" not in spec:
        return None
    import subprocess
    import numpy as np
    subprocess.run([str(bin_path), "entities", str(out)], check=True)
    return np.fromfile(out, dtype=np.float32).reshape(spec["entity"]["n_rows"], -1)


def game_of(path) -> str | None:
    """The game a file's weights were trained on, as its spec names it ("brass",
    "mtg-play:set:FDN"), or None if nothing says. An exported net names it, and
    so does a state.pt saved since 2026-12-21. An older state is traced: its run
    folder's spec, the net exported beside it, the state it was made from."""
    import json
    path = Path(path)
    if path.suffix == ".safetensors":
        from safetensors import safe_open
        with safe_open(str(path), "pt") as f:
            return (f.metadata() or {}).get("game")
    st = torch.load(path, weights_only=False, map_location="cpu")
    if st.get("game"):
        return st["game"]
    if path.name == "state.pt":  # a run's own state
        spec = path.with_name("spec.json")
        if spec.exists():
            return json.loads(spec.read_text())["game"]
        beside = sorted(path.parent.glob("nets/*.safetensors"))[:1]
    else:  # X.state.pt or X.pt, exported as X.safetensors
        beside = [path.with_name(path.name.removesuffix(".pt").removesuffix(".state") + ".safetensors")]
    for net in beside:
        if net.exists():
            return game_of(net)
    src = (st.get("from") or {}).get("state")
    return game_of(src) if src and Path(src).exists() else None


def check_game(path, game: str, said: str | None = None):
    """Stops a run that would start from another game's weights. Two card lists
    of the same length load into each other without an error, and then every
    card is read as another one. `said`: the game the user named for a file
    that doesn't say (--init-game)."""
    have = game_of(path) or said
    if have is None:
        raise SystemExit(f"{path} doesn't say which game its weights were trained on (states saved before 2026-12-21 "
                         f"don't). If you know it was {game}, add: --init-game {game}")
    if have != game:
        same_layer = have.split(":")[0] == game.split(":")[0]
        raise SystemExit(f"{path} holds weights for {have}, but this run plays {game}."
                         + (" Carry the net over first: mtg/tools/net_to_set.py" if same_layer and have.startswith("mtg-") else ""))


def lead_of(s):
    """Per seat: its score minus the best other seat's ([B, P] tensor).
    Padding seats should hold scores no higher than real ones (0 for VP)."""
    P = s.shape[1]
    eye = torch.eye(P, dtype=torch.bool, device=s.device)
    others = s[:, None, :].expand(-1, P, -1).masked_fill(eye[None], float("-inf"))
    return s - others.max(2).values


class Block(nn.Module):
    def __init__(self, w: int):
        super().__init__()
        self.ln = nn.LayerNorm(w)
        self.fc1 = nn.Linear(w, w)
        self.fc2 = nn.Linear(w, w)

    def forward(self, h):
        return h + self.fc2(F.relu(self.fc1(self.ln(h))))


class Net(nn.Module):
    def __init__(self, spec: dict, width: int = 256, blocks: int = 6, head: int = 128, residual: bool = False,
                 lead: bool = False, styles: int = 0, ids: bool = True, ent_hidden: int = 256,
                 critic_dense: int = 0, mode: int = 0):
        super().__init__()
        self.spec = spec
        self.mode = mode
        self.width, self.n_blocks, self.head, self.residual, self.lead = width, blocks, head, residual, lead
        self.styles = styles
        self.ids, self.ent_hidden = ids, ent_hidden
        self.value_detach = False  # ppo --value-detach: value heads don't train the trunk
        # ppo --critic-dense W: the critic is its own small net (width W, one
        # block) on the dense observation and hidden features only; no card
        # ids, no shared trunk (reports/Critic study 2026-12-17.md).
        self.critic_dense = critic_dense
        self.ent = spec.get("entity")
        P, A = spec["max_players"], len(spec["aux_names"])
        self.P, self.n_aux = P, A
        self.register_buffer("obs_scale", torch.tensor(spec["obs_scale"], dtype=torch.float32), persistent=False)
        self.register_buffer("hid_scale", torch.tensor(spec["hidden_scale"], dtype=torch.float32), persistent=False)
        self.stem = nn.Linear(spec["d_obs"], width)
        self.blocks = nn.ModuleList([Block(width) for _ in range(blocks)])
        self.ln_f = nn.LayerNorm(width)
        self.policy = nn.Linear(width, spec["n_actions"])
        self.value1 = nn.Linear(width, head)
        self.value2 = nn.Linear(head, P)
        self.hid_stem = nn.Linear(spec["d_hidden"], head)
        self.critic1 = nn.Linear(width + head, head)
        self.critic2 = nn.Linear(head, P)
        if lead:
            self.critic_lead = nn.Linear(head, P)
        if critic_dense:
            cw = critic_dense
            self.dc_stem = nn.Linear(spec["d_obs"], cw)
            self.dc_block = Block(cw)
            self.dc_ln = nn.LayerNorm(cw)
            self.dc_hid = nn.Linear(spec["d_hidden"], head)
            self.dc1 = nn.Linear(cw + head, head)
            self.dc2 = nn.Linear(head, P)
            if lead:
                self.dc_lead = nn.Linear(head, P)
        self.aux1 = nn.Linear(width, head)
        self.aux2 = nn.Linear(head, P * A)
        self.n_sparse = spec.get("n_sparse", 0)
        self.d_action = spec.get("d_action", 0)
        if not self.ent:
            self.ids = True
        if self.n_sparse:
            if self.ids:
                self.sparse = nn.Embedding(self.n_sparse, width)
                nn.init.normal_(self.sparse.weight, std=0.02)
            self.hsparse = nn.Embedding(self.n_sparse, head)
            nn.init.normal_(self.hsparse.weight, std=0.02)
        if self.ent:
            e = self.ent
            self.ent1 = nn.Linear(e["dim"], ent_hidden)
            self.ent_out = nn.Linear(ent_hidden, e["sparse_div"] * width)
            self.ent_ctx = nn.Linear(ent_hidden, width)
            for m in (self.ent_out, self.ent_ctx):
                nn.init.normal_(m.weight, std=0.01)
                nn.init.zeros_(m.bias)
            self.register_buffer("table", torch.zeros(e["n_rows"], e["dim"]), persistent=False)
        if self.d_action:
            self.register_buffer("act_scale", torch.tensor(spec["action_scale"], dtype=torch.float32), persistent=False)
            self.act_q = nn.Linear(width, head)
            self.act1 = nn.Linear(self.d_action, head)
            self.act2 = nn.Linear(head, head)
            if self.ent:
                self.ent_act = nn.Linear(ent_hidden, head)
                nn.init.normal_(self.ent_act.weight, std=0.01)
                nn.init.zeros_(self.ent_act.bias)
            # Start with no feature term, like the id head.
            nn.init.zeros_(self.act_q.weight)
            nn.init.zeros_(self.act_q.bias)
        if styles:
            # Style slots (LEAGUE.md D3), added to the stem; zero at the start,
            # so every slot starts as the net it was initialised from.
            self.style = nn.Embedding(styles, width)
            nn.init.zeros_(self.style.weight)
        # Start the policy near uniform.
        nn.init.zeros_(self.policy.weight)
        nn.init.zeros_(self.policy.bias)

    def set_entities(self, table):
        """The entity rows (n_rows x dim float tensor or numpy array)."""
        t = torch.as_tensor(table, dtype=torch.float32).reshape(self.ent["n_rows"], -1)
        if t.shape[1] < self.ent1.in_features:
            raise ValueError(f"entity table has {t.shape[1]} features, the net reads {self.ent1.in_features}")
        self.table = t[:, :self.ent1.in_features].contiguous().to(self.ent1.weight.device)

    def load_state_dict(self, sd, strict: bool = True, assign: bool = False):
        """Pads the first layers' input columns when the game's inputs grew
        since the weights were saved (new inputs start with zero weight)."""
        sd = dict(sd)
        for name in ("ent1", "stem", "act1", "dc_stem"):
            w, layer = sd.get(name + ".weight"), getattr(self, name, None)
            if layer is not None and w is not None and w.shape[1] < layer.in_features:
                sd[name + ".weight"] = torch.cat([w, w.new_zeros(w.shape[0], layer.in_features - w.shape[1])], 1)
        return super().load_state_dict(sd, strict=strict, assign=assign)

    def _enc(self):
        return F.relu(self.ent1(self.table))

    @staticmethod
    def _sparse_sum(table, ids, row, rows: int, weight=None):
        """Per state, the sum of `table` rows named by (ids [T], row [T]):
        out[r] = sum of table[ids[t]] over t with row[t] == r. Written as a
        count matrix times the table, which is the same sum but much cheaper
        than gathering T rows and scattering them back (and its backward is
        one matrix product instead of a T-row scatter). Dense counts while
        they are small, a sparse matrix otherwise. `weight` [T] (bool or
        float) scales each reference (0 drops it)."""
        n = table.shape[0]
        w = torch.ones_like(ids, dtype=table.dtype) if weight is None else weight.to(table.dtype)
        if rows * n <= 64_000_000:
            counts = torch.zeros(rows, n, device=table.device, dtype=table.dtype)
            counts.index_put_((row, ids), w, accumulate=True)
            return counts @ table
        counts = torch.sparse_coo_tensor(torch.stack([row, ids]), w, (rows, n), device=table.device).coalesce()
        return torch.sparse.mm(counts, table)

    @classmethod
    def _bag(cls, emb, sp, rows: int):
        """Sum of embedding rows per state. sp = (ids [T], row [T]) or None."""
        if sp is not None and len(sp[0]):
            return cls._sparse_sum(emb.weight, sp[0], sp[1], rows)
        return torch.zeros(rows, emb.embedding_dim, device=emb.weight.device)

    def trunk(self, obs_u8, sp=None, style=None):
        h = self.stem(obs_u8.float() * self.obs_scale)
        if self.n_sparse and self.ids:
            h = h + self._bag(self.sparse, sp, h.shape[0])
        self._enc_cache = None
        if self.ent:
            enc = self._enc()
            self._enc_cache = enc
            e = self.ent
            h = h + self.ent_ctx(enc[e["context_row"]])[None, :]
            if self.n_sparse and sp is not None and len(sp[0]):
                # Row-major (row, slot) flattening lines up with sparse ids.
                per_id = self.ent_out(enc).reshape(-1, self.width)
                ids, row = sp
                ok = ids < per_id.shape[0]
                # Out-of-range ids count zero (a weight, not boolean
                # indexing, which would make the host wait for the device).
                h = h + self._sparse_sum(per_id, torch.where(ok, ids, 0), row, h.shape[0], weight=ok)
        if self.styles:
            if style is None:
                style = torch.zeros(h.shape[0], dtype=torch.long, device=h.device)
            h = h + self.style(style)
        h = F.relu(h)
        for b in self.blocks:
            h = b(h)
        return F.relu(self.ln_f(h))

    def policy_logits(self, z, ids, mask, act=None):
        """Logits of the legal actions, padded: ids / mask [B, L]; act =
        (features [T, d_action] u8, row [T], col [T]) for the T real entries,
        or None. Padding gets -1e9."""
        lg = self.policy(z).gather(1, ids)
        if not self.ids:
            lg = lg * 0
        if self.d_action:
            f, row, col = act
            pre = self.act1(f.float() * self.act_scale)
            if self.ent:
                e = self.ent
                enc = self._enc_cache if self._enc_cache is not None else self._enc()
                aid = ids[row, col]
                r = (aid - e["action_offset"]) // max(e["action_div"], 1)
                ok = (aid >= e["action_offset"]) & (r < e["n_rows"])
                add = self.ent_act(enc)[r.clamp(0, e["n_rows"] - 1)] * ok[:, None]
                pre = pre + add
            a = self.act2(F.relu(pre))
            bonus = (self.act_q(z)[row] * a).sum(1)
            # Each (row, col) names one legal action, so no accumulation is
            # needed (the accumulating path sorts and is much slower).
            lg = lg + torch.zeros_like(lg).index_put((row, col), bonus)
        return lg.masked_fill(~mask, -1e9)

    def forward(self, obs_u8, hid_u8=None, baseline=None, sp=None, hsp=None, style=None):
        """obs_u8 [B, d_obs]; hid_u8 [B, d_hidden] or None; baseline [B, P]
        (score units, relative seats) or None; sp / hsp = sparse public /
        hidden ids as (ids [T], row [T]) or None. Returns z (the trunk, for
        `policy_logits`), value, critic, aux, with value / critic / aux in
        network units (score / scale)."""
        z = self.trunk(obs_u8, sp, style)
        zv = z.detach() if self.value_detach else z
        value = self.value2(F.relu(self.value1(zv)))
        critic = None
        if hid_u8 is not None and self.critic_dense:
            zc = F.relu(self.dc_ln(self.dc_block(self.dc_stem(obs_u8.float() * self.obs_scale))))
            hid = F.relu(self.dc_hid(hid_u8.float() * self.hid_scale))
            hc = F.relu(self.dc1(torch.cat([zc, hid], 1)))
            critic = self.dc2(hc)
            lead = self.dc_lead(hc) if self.lead else None
        elif hid_u8 is not None:
            hid = self.hid_stem(hid_u8.float() * self.hid_scale)
            if self.n_sparse:
                hid = hid + self._bag(self.hsparse, hsp, hid.shape[0])
            hid = F.relu(hid)
            hc = F.relu(self.critic1(torch.cat([zv, hid], 1)))
            critic = self.critic2(hc)
            lead = self.critic_lead(hc) if self.lead else None
        if self.residual and baseline is not None:
            b = baseline / self.spec["score_scale"]
            value = value + b
            if critic is not None:
                critic = critic + b
                if lead is not None:
                    lead = lead + lead_of(b)
        if critic is not None and lead is not None:
            critic = torch.cat([critic, lead], 1)
        aux = self.aux2(F.relu(self.aux1(z))).view(z.shape[0], self.P, self.n_aux)
        return z, value, critic, aux

    def arch(self) -> dict:
        return {"width": self.width, "blocks": self.n_blocks, "head": self.head, "residual": self.residual,
                "lead": self.lead, "styles": self.styles, "ids": self.ids, "ent_hidden": self.ent_hidden,
                "critic_dense": self.critic_dense, "mode": self.mode}


EXPORTED = ("stem.", "blocks.", "ln_f.", "policy.", "value1.", "value2.", "sparse.", "act_q.", "act1.", "act2.",
            "style.", "ent1.", "ent_out.", "ent_ctx.", "ent_act.")


def replace_file(tmp, dst, wait_s: float = 120.0):
    """os.replace(tmp, dst), retried while Windows refuses it: it won't
    replace a file another process has open (trainctl sending state.pt to a
    mirror, a dashboard read), even when the reader allows deletes. Those
    reads take seconds; past `wait_s` the error is raised."""
    import time
    t0, pause = time.time(), 0.1
    while True:
        try:
            os.replace(tmp, dst)
            return
        except PermissionError:
            if os.name != "nt" or time.time() - t0 > wait_s:
                raise
            time.sleep(pause)
            pause = min(2.0, pause * 2)


def export(model: Net, out: Path, note: str = "", step: int = 0):
    """Write the play-time tensors as safetensors for selfplay/src/nn.rs
    (atomic: OUT.tmp then rename)."""
    from safetensors.torch import save_file

    sd = {k: v.detach().float().cpu().contiguous().clone() for k, v in model.state_dict().items() if k.startswith(EXPORTED)}
    if not model.ids:
        sd["policy.weight"].zero_()
        sd["policy.bias"].zero_()
    spec = model.spec
    meta = {
        "format": FORMAT,
        "game": spec["game"],
        "encoder_version": str(spec["encoder_version"]),
        "rules_version": str(spec["rules_version"]),
        "d_obs": str(spec["d_obs"]),
        "n_actions": str(spec["n_actions"]),
        "max_players": str(spec["max_players"]),
        "n_sparse": str(spec.get("n_sparse", 0)),
        "d_action": str(spec.get("d_action", 0)),
        "width": str(model.width),
        "blocks": str(model.n_blocks),
        "residual": "1" if model.residual else "0",
        "mode": str(model.mode),
        "step": str(step),
        "note": note,
    }
    out = Path(out)
    tmp = out.with_name(out.name + ".tmp")
    save_file(sd, str(tmp), metadata=meta)
    with open(tmp, "r+b") as f:  # writable: fsync needs it on Windows
        os.fsync(f.fileno())
    replace_file(tmp, out)
