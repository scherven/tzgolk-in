"""Deck strength S(D): the bridge from games to draft and build rewards.

REWARDS.md §3. A Bradley–Terry model over decks:

    P(D_a beats D_b | a on the play) = σ(s(D_a) − s(D_b) + δ·play)
    s(D) = Σ_card count(D, card)·w_card / scale  (+ land-count terms)

fitted by L2-regularised logistic regression on every decided game. This is
the linear first version: card weights are shared across decks, so tens of
thousands of 3-game decks still give a usable estimate. The net version
(set encoder + matchup term) replaces `s` later with the same interface.

S(D) = mean over a reference field F of σ(s(D) − s(D_b)), i.e. the deck's
expected win rate against recent decks.

Usage:
    python3 deck_strength.py runs/*.jsonl --out model.json [--l2 1.0]
Writes card weights, δ, per-deck s and S, fit diagnostics (held-out log loss
and calibration), and a per-card table (weight, GIH WR, games).
"""

from __future__ import annotations

import argparse
import json
import math
import random
import signal
import sys
from collections import Counter, defaultdict
from pathlib import Path

import numpy as np

from events import BASICS, deck_id, games, read_events


def deck_features(deck: list[str], vocab: dict[str, int]) -> np.ndarray:
    x = np.zeros(len(vocab), dtype=np.float32)
    counts = Counter(deck)
    for name, n in counts.items():
        if name in BASICS:
            continue
        i = vocab.get(name)
        if i is not None:
            x[i] += n
    # Land count and spell count enter as their own features (curve/mana).
    x[vocab["#lands"]] = sum(n for c, n in counts.items() if c in BASICS)
    return x


class DeckModel:
    def __init__(self, vocab: dict[str, int], w: np.ndarray, delta: float):
        self.vocab = vocab
        self.w = w
        self.delta = delta

    def s(self, deck: list[str]) -> float:
        return float(deck_features(deck, self.vocab) @ self.w)

    def p_win(self, deck_a: list[str], deck_b: list[str], a_on_play: bool | None = None) -> float:
        z = self.s(deck_a) - self.s(deck_b)
        if a_on_play is not None:
            z += self.delta if a_on_play else -self.delta
        return 1.0 / (1.0 + math.exp(-z))

    def strength(self, deck: list[str], field: list[float]) -> float:
        """S(D): mean win probability against the field's s values."""
        s = self.s(deck)
        f = np.asarray(field)
        return float(np.mean(1.0 / (1.0 + np.exp(-(s - f)))))

    def to_json(self) -> dict:
        names = sorted(self.vocab, key=self.vocab.get)
        return {"delta": self.delta, "weights": {n: float(self.w[self.vocab[n]]) for n in names}}

    @classmethod
    def from_json(cls, data: dict) -> "DeckModel":
        names = list(data["weights"])
        vocab = {n: i for i, n in enumerate(names)}
        return cls(vocab, np.array([data["weights"][n] for n in names], dtype=np.float64), data["delta"])


def collect(paths: list[str]):
    """Decks and decided games (deck_a, deck_b, a_on_play, a_won)."""
    decks: dict[str, list[str]] = {}
    rows = []
    for event in read_events(*paths):
        for seat, deck in enumerate(event["decks"]):
            decks[deck_id(event, seat)] = deck
        for _, game in games(event):
            if game["winner"] is None or game["end"]["kind"] != "game_over":
                continue
            a, b = game["seats"]
            on_play = None if game["first"] is None else game["first"] == a
            rows.append((deck_id(event, a), deck_id(event, b), on_play, game["winner"] == a, game))
    return decks, rows


def fit(decks, rows, l2: float, iters: int = 300, seed: int = 0):
    names = sorted({c for d in decks.values() for c in d if c not in BASICS})
    vocab = {n: i for i, n in enumerate(names)}
    vocab["#lands"] = len(vocab)
    feats = {k: deck_features(d, vocab) for k, d in decks.items()}
    rng = random.Random(seed)
    order = list(range(len(rows)))
    rng.shuffle(order)
    n_hold = max(1, len(rows) // 10)
    hold, train = set(order[:n_hold]), order[n_hold:]

    def design(idx):
        X = np.stack([feats[rows[i][0]] - feats[rows[i][1]] for i in idx]) if idx else np.zeros((0, len(vocab)))
        play = np.array([0.0 if rows[i][2] is None else (1.0 if rows[i][2] else -1.0) for i in idx])
        y = np.array([1.0 if rows[i][3] else 0.0 for i in idx])
        return np.column_stack([X, play]), y

    Xt, yt = design(train)
    Xh, yh = design(sorted(hold))
    d = Xt.shape[1]
    theta = np.zeros(d)
    reg = np.full(d, l2)
    reg[-1] = 1e-6  # δ is not shrunk
    # Newton steps on the regularised log loss; d is a few hundred for one set.
    for _ in range(iters):
        z = Xt @ theta
        p = 1.0 / (1.0 + np.exp(-z))
        grad = Xt.T @ (p - yt) + reg * theta
        H = (Xt * (p * (1 - p))[:, None]).T @ Xt + np.diag(reg)
        step = np.linalg.solve(H, grad)
        theta -= step
        if np.max(np.abs(step)) < 1e-7:
            break

    def logloss(X, y):
        if len(y) == 0:
            return float("nan")
        p = np.clip(1.0 / (1.0 + np.exp(-(X @ theta))), 1e-9, 1 - 1e-9)
        return float(-np.mean(y * np.log(p) + (1 - y) * np.log(1 - p)))

    model = DeckModel(vocab, theta[:-1], float(theta[-1]))
    diag = {
        "games_train": len(train),
        "games_held_out": len(hold),
        "logloss_train": logloss(Xt, yt),
        "logloss_held_out": logloss(Xh, yh),
        "logloss_coin": math.log(2),
        "calibration_held_out": calibration(Xh @ theta, yh),
    }
    return model, diag


def calibration(z, y, bins: int = 5):
    if len(y) == 0:
        return []
    p = 1.0 / (1.0 + np.exp(-z))
    edges = np.linspace(0, 1, bins + 1)
    out = []
    for lo, hi in zip(edges[:-1], edges[1:]):
        m = (p >= lo) & (p < hi if hi < 1 else p <= hi)
        if m.sum():
            out.append({"bin": [round(lo, 2), round(hi, 2)], "n": int(m.sum()), "pred": float(p[m].mean()), "actual": float(y[m].mean())})
    return out


def card_table(decks, rows, model: DeckModel):
    """Per card: weight, games in deck, GIH (drawn) games and win rate."""
    stats = defaultdict(lambda: {"in_deck": 0, "gih": 0, "gih_wins": 0})
    for a, b, _, a_won, game in rows:
        for p, (deck, won) in enumerate(((a, a_won), (b, not a_won))):
            for name in set(decks[deck]) - BASICS:
                stats[name]["in_deck"] += 1
            for name in set(game["drawn"][p]) - BASICS:
                stats[name]["gih"] += 1
                stats[name]["gih_wins"] += int(won)
    table = {}
    for name, i in model.vocab.items():
        if name.startswith("#"):
            continue
        s = stats[name]
        table[name] = {
            "weight": float(model.w[i]),
            "in_deck_games": s["in_deck"],
            "gih_games": s["gih"],
            "gih_wr": s["gih_wins"] / s["gih"] if s["gih"] else None,
        }
    return table


def main():
    # macOS Accelerate BLAS raises spurious divide/overflow flags in matmul
    # (numpy 2.x); results are checked finite below instead.
    np.seterr(all="ignore")
    signal.signal(signal.SIGINT, lambda *_: sys.exit("interrupted; nothing written"))
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("events", nargs="+")
    ap.add_argument("--out", required=True)
    ap.add_argument("--l2", type=float, default=1.0)
    args = ap.parse_args()

    decks, rows = collect(args.events)
    if len(rows) < 20:
        sys.exit(f"only {len(rows)} decided games; need more")
    model, diag = fit(decks, rows, args.l2)
    if not np.all(np.isfinite(model.w)):
        sys.exit("fit diverged (non-finite weights); raise --l2")
    field = [model.s(d) for d in decks.values()]
    per_deck = {k: {"s": model.s(d), "S": model.strength(d, field)} for k, d in decks.items()}
    out = {
        "model": model.to_json(),
        "diagnostics": diag,
        "decks": per_deck,
        "cards": card_table(decks, rows, model),
    }
    tmp = Path(args.out).with_suffix(".tmp")
    tmp.write_text(json.dumps(out, indent=1))
    tmp.replace(args.out)
    print(json.dumps(diag, indent=1))
    top = sorted(out["cards"].items(), key=lambda kv: -kv[1]["weight"])
    print("top cards by weight:", ", ".join(f"{n} {v['weight']:+.2f}" for n, v in top[:10]))
    print("bottom:", ", ".join(f"{n} {v['weight']:+.2f}" for n, v in top[-5:]))


if __name__ == "__main__":
    main()
