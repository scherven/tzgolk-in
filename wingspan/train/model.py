"""The Wingspan network (PyTorch). Must match `src/nn.rs` exactly.

    x      = dense * SCALE
    h      = relu(stem_dense(x) + sum(stem_cards[rows]))
    block  : h = h + fc2(relu(fc1(LN(h))))
    z      = relu(ln_f(h))
    policy = policy(z)                      N_STEP_IDS logits, masked to legal
    value  = value2(relu(value1(z)))        5 logits over relative seats
    score  = score2(relu(score1(z)))        5, final score / 100

Tensor names are the contract with the Rust loader; `export.py` writes them.
"""

from __future__ import annotations

import torch
import torch.nn as nn
import torch.nn.functional as F


class Block(nn.Module):
    def __init__(self, w: int):
        super().__init__()
        self.ln = nn.LayerNorm(w)
        self.fc1 = nn.Linear(w, w)
        self.fc2 = nn.Linear(w, w)

    def forward(self, h):
        return h + self.fc2(F.relu(self.fc1(self.ln(h))))


class WingspanNet(nn.Module):
    def __init__(self, schema: dict, width: int = 256, blocks: int = 4, head: int = 64):
        super().__init__()
        enc = schema["encoder"] if "encoder" in schema else schema
        self.d_dense = enc["d_dense"]
        self.n_card_rows = enc["n_card_rows"]
        self.n_actions = enc["n_actions"]
        self.max_players = enc["max_players"]
        self.width, self.n_blocks, self.head = width, blocks, head
        self.register_buffer("scale", torch.tensor(enc["scales"], dtype=torch.float32), persistent=False)
        self.stem_dense = nn.Linear(self.d_dense, width)
        # One extra row (index n_card_rows) is the padding row; it is not exported.
        self.stem_cards = nn.EmbeddingBag(self.n_card_rows + 1, width, mode="sum",
                                          padding_idx=self.n_card_rows)
        nn.init.normal_(self.stem_cards.weight, std=0.02)
        with torch.no_grad():
            self.stem_cards.weight[self.n_card_rows].zero_()
        self.blocks = nn.ModuleList([Block(width) for _ in range(blocks)])
        self.ln_f = nn.LayerNorm(width)
        self.policy = nn.Linear(width, self.n_actions)
        self.value1 = nn.Linear(width, head)
        self.value2 = nn.Linear(head, self.max_players)
        self.score1 = nn.Linear(width, head)
        self.score2 = nn.Linear(head, self.max_players)

    def forward(self, dense_u8: torch.Tensor, cards: torch.Tensor, card_weight: torch.Tensor | None = None):
        """dense_u8: [B, D] uint8 (or float); cards: [B, CAP] int64 with padding
        already mapped to n_card_rows. card_weight ([B, CAP] float) is a
        training-only per-row multiplier (card-dropout rescaling, train.py
        --drop-mode); None, as at inference and in nn.rs, is the plain sum."""
        x = dense_u8.float() * self.scale
        if card_weight is None:
            h = self.stem_dense(x) + self.stem_cards(cards)
        else:
            h = self.stem_dense(x) + self.stem_cards(cards, per_sample_weights=card_weight)
        h = F.relu(h)
        for b in self.blocks:
            h = b(h)
        z = F.relu(self.ln_f(h))
        return (self.policy(z),
                self.value2(F.relu(self.value1(z))),
                self.score2(F.relu(self.score1(z))))

    def arch(self) -> dict:
        return {"width": self.width, "blocks": self.n_blocks, "head": self.head}
