# Copied verbatim from mtg/tools/net_study_aux.py on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
"""Extra training targets for mtg/tools/net_study.py, all read off the logged
games themselves (KataGo's idea: many cheap labels per game next to the one
bit of who won).

  future  both sides' life, power, creatures, lands and hand size 2 turns
          later, 6 turns later and at the last decision of the game
  length  turns left
  cards   per card: mine in hand: will it have left it for play by my last
          decision? on either battlefield: is it still there then?
  td      not a head: the value target itself becomes a TD(lambda) return
          built from values of nets that never saw the game (`td_targets`)

CFG "aux" = {"future": weight, "length": weight, "cards": weight}.
"""
import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

SLOTS = 14
FEATS = [0, 9, 7, 5, 2]  # offsets in a side's 24 bytes: life + 20, power, creatures, lands, hand
SCALE = np.array([10.0, 8.0, 4.0, 4.0, 4.0], np.float32)
HORIZONS = (2, 6, None)


def _last_per(key: np.ndarray):
    """Index of the last row with the same key, per row (rows in play order)."""
    u, inv = np.unique(key, return_inverse=True)
    last = np.zeros(len(u), np.int64)
    last[inv] = np.arange(len(key))  # later rows overwrite
    return last[inv]


def future_targets(g) -> np.ndarray:
    """[N, horizons x 2 sides x features]: the mover's side first."""
    o = g.obs_np
    n = len(o)
    me, opp = o[:, [48 + f for f in FEATS]], o[:, [72 + f for f in FEATS]]
    flip = g.mover.astype(bool)
    seat0, seat1 = np.where(flip[:, None], opp, me), np.where(flip[:, None], me, opp)
    turn, game = o[:, 0].astype(np.int64), g.game.astype(np.int64)
    end = _last_per(game)
    key = game * 1000 + turn  # increasing: games are stored one after the other, turns only grow
    assert (np.diff(key) >= 0).all(), "records are not in play order"
    out = []
    for h in HORIZONS:
        j = end if h is None else np.minimum(np.searchsorted(key, key + h, "left"), end)
        a, b = seat0[j].astype(np.float32), seat1[j].astype(np.float32)
        out += [np.where(flip[:, None], b, a) / SCALE, np.where(flip[:, None], a, b) / SCALE]
    return np.concatenate(out, 1).astype(np.float16), ((turn[end] - turn) / 8.0).astype(np.float16)


def card_targets(g, n_cards: int, block: int = 40_000) -> np.ndarray:
    """[N, L] aligned with the padded ids: share of the copies for which the
    answer is yes, or -1 where there is no question."""
    ids = g.ids.cpu().numpy()
    N, L = ids.shape
    last = _last_per(g.game.astype(np.int64) * 2 + g.mover)
    fin, inv = np.unique(last, return_inverse=True)
    pad = n_cards * SLOTS

    def counts(rows, slots):
        a = ids[rows]
        ok = (a < pad) & np.isin(a % SLOTS, slots)
        r = np.broadcast_to(np.arange(len(rows))[:, None], a.shape)[ok]
        return np.bincount(r * n_cards + a[ok] // SLOTS, minlength=len(rows) * n_cards).reshape(len(rows), n_cards).astype(np.int16)

    used, mine, theirs = [np.concatenate([counts(fin[i:i + block], s) for i in range(0, len(fin), block)])
                          for s in ((1, 2, 3, 4, 9), (1, 2), (5, 6))]
    out = np.full((N, L), -1, np.float16)
    for i in range(0, N, block):
        rows = np.arange(i, min(N, i + block))
        a, f = ids[rows], inv[rows]
        card, slot, real = np.minimum(a // SLOTS, n_cards - 1), a % SLOTS, (a < pad) & (a >= SLOTS)  # card 0: tokens
        rr = np.broadcast_to(np.arange(len(rows))[:, None], a.shape)
        now_used, hand = counts(rows, (1, 2, 3, 4, 9)), counts(rows, (0,))
        now_m, now_t = counts(rows, (1, 2)), counts(rows, (5, 6))
        t = np.full(a.shape, -1.0, np.float32)
        gone = np.clip(used[f] - now_used, 0, None) / np.maximum(hand, 1)
        for m, v in (((slot == 0), gone), (np.isin(slot, (1, 2)), mine[f] / np.maximum(now_m, 1)), (np.isin(slot, (5, 6)), theirs[f] / np.maximum(now_t, 1))):
            m = m & real
            t[m] = np.minimum(v[rr[m], card[m]], 1.0)
        out[rows] = t
    return out


def td_targets(g, v: np.ndarray, lam: float) -> np.ndarray:
    """TD(lambda) returns in the mover's view, per decision: from the next
    decision's value v (P(win) x 2 - 1 of its mover) and the final result."""
    n = g.n
    out = g.y.copy()  # the last decision of a game: its result
    sign = np.where(g.mover[1:] == g.mover[:-1], 1.0, -1.0)
    same = g.game[1:] == g.game[:-1]
    # Backward recursion, vectorised over games by position from the end.
    end = _last_per(g.game.astype(np.int64))
    back = end - np.arange(n)
    order = np.argsort(back, kind="stable")
    cut = np.searchsorted(back[order], np.arange(back.max() + 2))
    for d in range(1, back.max() + 1):
        i = order[cut[d]:cut[d + 1]]
        assert same[i].all()
        out[i] = sign[i] * ((1 - lam) * v[i + 1] + lam * out[i + 1])
    return out.astype(np.float32)


class Aux(nn.Module):
    def __init__(self, cfg, tr, tu, model, st):
        super().__init__()
        self.w, self.g, dev = cfg["aux"], tr, st.dev
        W = cfg["width"]
        ex = tr.extra
        if ("future" in self.w or "length" in self.w) and "future" not in ex:
            f, n = future_targets(tr)
            ex["future"], ex["length"] = torch.from_numpy(f).to(dev), torch.from_numpy(n).to(dev)
        if "cards" in self.w and "cards" not in ex:
            ex["cards"] = torch.from_numpy(card_targets(tr, st.spec["n_sparse"] // SLOTS)).to(dev)
        if "future" in self.w:
            self.future = nn.Sequential(nn.Linear(W, 128), nn.ReLU(), nn.Linear(128, ex["future"].shape[1]))
        if "length" in self.w:
            self.length = nn.Sequential(nn.Linear(W, 64), nn.ReLU(), nn.Linear(64, 1))
        if "cards" in self.w:
            self.cards = nn.Linear(W, st.spec["n_sparse"] + 1)
        self.to(dev)

    def loss(self, z, rows, r):
        ex, tot = self.g.extra, 0.0
        if "future" in self.w:
            tot = tot + self.w["future"] * F.smooth_l1_loss(self.future(z), ex["future"][r].float())
        if "length" in self.w:
            tot = tot + self.w["length"] * F.smooth_l1_loss(self.length(z)[:, 0], ex["length"][r].float())
        if "cards" in self.w:
            t = ex["cards"][r].float()
            lg = self.cards(z).gather(1, self.g.ids[r].long())
            m = (t >= 0).float()
            tot = tot + self.w["cards"] * (F.binary_cross_entropy_with_logits(lg, t.clamp(0, 1), reduction="none") * m).sum() / m.sum().clamp(min=1)
        return tot
