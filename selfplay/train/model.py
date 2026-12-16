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
                 lead: bool = False, styles: int = 0):
        super().__init__()
        self.spec = spec
        self.width, self.n_blocks, self.head, self.residual, self.lead = width, blocks, head, residual, lead
        self.styles = styles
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
        self.aux1 = nn.Linear(width, head)
        self.aux2 = nn.Linear(head, P * A)
        self.n_sparse = spec.get("n_sparse", 0)
        self.d_action = spec.get("d_action", 0)
        if self.n_sparse:
            self.sparse = nn.Embedding(self.n_sparse, width)
            self.hsparse = nn.Embedding(self.n_sparse, head)
            nn.init.normal_(self.sparse.weight, std=0.02)
            nn.init.normal_(self.hsparse.weight, std=0.02)
        if self.d_action:
            self.register_buffer("act_scale", torch.tensor(spec["action_scale"], dtype=torch.float32), persistent=False)
            self.act_q = nn.Linear(width, head)
            self.act1 = nn.Linear(self.d_action, head)
            self.act2 = nn.Linear(head, head)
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

    @staticmethod
    def _bag(emb, sp, rows: int):
        """Sum of embedding rows per state. sp = (ids [T], row [T]) or None."""
        out = torch.zeros(rows, emb.embedding_dim, device=emb.weight.device)
        if sp is not None and len(sp[0]):
            out = out.index_add(0, sp[1], emb(sp[0]))
        return out

    def trunk(self, obs_u8, sp=None, style=None):
        h = self.stem(obs_u8.float() * self.obs_scale)
        if self.n_sparse:
            h = h + self._bag(self.sparse, sp, h.shape[0])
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
        if self.d_action:
            f, row, col = act
            a = self.act2(F.relu(self.act1(f.float() * self.act_scale)))
            bonus = (self.act_q(z)[row] * a).sum(1)
            lg = lg.index_put((row, col), bonus, accumulate=True)
        return lg.masked_fill(~mask, -1e9)

    def forward(self, obs_u8, hid_u8=None, baseline=None, sp=None, hsp=None, style=None):
        """obs_u8 [B, d_obs]; hid_u8 [B, d_hidden] or None; baseline [B, P]
        (score units, relative seats) or None; sp / hsp = sparse public /
        hidden ids as (ids [T], row [T]) or None. Returns z (the trunk, for
        `policy_logits`), value, critic, aux, with value / critic / aux in
        network units (score / scale)."""
        z = self.trunk(obs_u8, sp, style)
        value = self.value2(F.relu(self.value1(z)))
        critic = None
        if hid_u8 is not None:
            hid = self.hid_stem(hid_u8.float() * self.hid_scale)
            if self.n_sparse:
                hid = hid + self._bag(self.hsparse, hsp, hid.shape[0])
            hid = F.relu(hid)
            hc = F.relu(self.critic1(torch.cat([z, hid], 1)))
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
                "lead": self.lead, "styles": self.styles}


EXPORTED = ("stem.", "blocks.", "ln_f.", "policy.", "value1.", "value2.", "sparse.", "act_q.", "act1.", "act2.",
            "style.")


def export(model: Net, out: Path, note: str = "", step: int = 0):
    """Write the play-time tensors as safetensors for selfplay/src/nn.rs
    (atomic: OUT.tmp then rename)."""
    from safetensors.torch import save_file

    sd = {k: v.detach().float().cpu().contiguous().clone() for k, v in model.state_dict().items() if k.startswith(EXPORTED)}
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
        "step": str(step),
        "note": note,
    }
    out = Path(out)
    tmp = out.with_name(out.name + ".tmp")
    save_file(sd, str(tmp), metadata=meta)
    with open(tmp, "rb") as f:
        os.fsync(f.fileno())
    os.replace(tmp, out)
