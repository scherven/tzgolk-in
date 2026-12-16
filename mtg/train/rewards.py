"""Reward terms, by name. rewards.toml chooses and weights them.

A term is a function of a SeatContext (one seat of one event, with the
fitted deck model at hand). Add a term by writing a function and decorating
it with the registry it belongs to; the config can then name it.

    TERMINALS  (ctx) -> float            end-of-draft / build values
    SHAPERS    (ctx, cfg) -> list[float] one per pick (dense pick shaping)
    BASELINES  (ctx) -> float            subtracted from the build reward
"""

from __future__ import annotations

import hashlib
import json
import tomllib
from dataclasses import dataclass, field
from functools import cached_property
from pathlib import Path
from typing import Callable

from deck_strength import DeckModel
from events import BASICS, games

DEFAULT_CONFIG = Path(__file__).with_name("rewards.toml")

TERMINALS: dict[str, Callable] = {}
SHAPERS: dict[str, Callable] = {}
BASELINES: dict[str, Callable] = {}


def register(table: dict):
    def deco(fn):
        table[fn.__name__] = fn
        return fn

    return deco


def load_config(path: str | Path | None = None) -> tuple[dict, str]:
    """(config, short hash). The hash covers the parsed config, not the text."""
    path = Path(path) if path else DEFAULT_CONFIG
    with open(path, "rb") as f:
        cfg = tomllib.load(f)
    digest = hashlib.sha256(json.dumps(cfg, sort_keys=True).encode()).hexdigest()[:12]
    return cfg, digest


@dataclass
class SeatContext:
    event: dict
    seat: int
    model: DeckModel
    field: list[float]
    cfg: dict
    extra: dict = field(default_factory=dict)

    @property
    def deck(self) -> list[str]:
        return self.event["decks"][self.seat]

    @property
    def pool(self) -> list[str]:
        return [p["card"] for p in self.event["picks"][self.seat]]

    def greedy_deck(self, pool: list[str]) -> list[str]:
        ds = self.cfg["deck_strength"]
        spells = sorted((c for c in pool if c not in BASICS), key=lambda c: -self.model.s([c]))
        deck = spells[: ds["spells"]]
        return deck + ["Plains"] * (ds["spells"] + ds["lands"] - len(deck))

    def potential(self, pool: list[str]) -> float:
        return self.model.strength(self.greedy_deck(pool), self.field)

    @cached_property
    def deck_S(self) -> float:
        return self.model.strength(self.deck, self.field)

    @cached_property
    def pool_S_star(self) -> float:
        return self.potential(self.pool)


# ── terminal terms ──────────────────────────────────────────────────────────


@register(TERMINALS)
def pool_strength(ctx: SeatContext) -> float:
    """S*(P): strength of the best deck the final pool can make."""
    return ctx.pool_S_star


@register(TERMINALS)
def deck_strength(ctx: SeatContext) -> float:
    """S(D) of the deck actually submitted (couples picks to the builder)."""
    return ctx.deck_S


@register(TERMINALS)
def match_win_rate(ctx: SeatContext) -> float:
    """Raw event result, draws half. High variance: 3 matches per event."""
    st = ctx.event["standings"][ctx.seat]
    played = st["match_wins"] + st["match_losses"] + st["match_draws"]
    return (st["match_wins"] + 0.5 * st["match_draws"]) / played if played else 0.5


@register(TERMINALS)
def game_win_rate(ctx: SeatContext) -> float:
    won = played = 0
    for _, g in games(ctx.event):
        if ctx.seat in g["seats"] and g["end"]["kind"] == "game_over":
            played += 1
            won += g["winner"] == ctx.seat
    return won / played if played else 0.5


# ── pick shaping ────────────────────────────────────────────────────────────


@register(SHAPERS)
def pool_potential(ctx: SeatContext, cfg: dict) -> list[float]:
    gamma = cfg.get("gamma", 1.0)
    pool, partial = ctx.pool, []
    phis = [ctx.potential([])]
    for card in pool:
        partial.append(card)
        phis.append(ctx.potential(partial))
    return [gamma * b - a for a, b in zip(phis, phis[1:])]


@register(SHAPERS)
def none(ctx: SeatContext, cfg: dict) -> list[float]:  # noqa: A001 - config name
    return [0.0] * len(ctx.pool)


# ── build baselines ─────────────────────────────────────────────────────────


@register(BASELINES)
def pool_best(ctx: SeatContext) -> float:
    return ctx.pool_S_star


BASELINES["none"] = lambda ctx: 0.0


# ── assembling targets ──────────────────────────────────────────────────────


def weighted(terms: dict[str, float], ctx: SeatContext) -> tuple[float, dict]:
    parts = {}
    for name, w in terms.items():
        if name not in TERMINALS:
            raise KeyError(f"unknown reward term '{name}'; known: {sorted(TERMINALS)}")
        parts[name] = TERMINALS[name](ctx)
    return sum(terms[n] * v for n, v in parts.items()), parts


def pick_targets(ctx: SeatContext) -> dict:
    cfg = ctx.cfg["pick"]
    terminal, parts = weighted(cfg["terms"], ctx)
    shaping_name = cfg.get("shaping", "none")
    if shaping_name not in SHAPERS:
        raise KeyError(f"unknown shaping '{shaping_name}'; known: {sorted(SHAPERS)}")
    shaping = [cfg.get("shaping_coef", 1.0) * x for x in SHAPERS[shaping_name](ctx, cfg)]
    rewards = list(shaping)
    if rewards:
        rewards[-1] += terminal
    gamma = cfg.get("gamma", 1.0)
    returns, g = [0.0] * len(rewards), 0.0
    for t in reversed(range(len(rewards))):
        g = rewards[t] + gamma * g
        returns[t] = g
    return {"terminal": terminal, "terminal_parts": parts, "rewards": rewards, "returns": returns}


def build_targets(ctx: SeatContext) -> dict:
    cfg = ctx.cfg["build"]
    value, parts = weighted(cfg["terms"], ctx)
    base_name = cfg.get("baseline", "none")
    if base_name not in BASELINES:
        raise KeyError(f"unknown build baseline '{base_name}'; known: {sorted(BASELINES)}")
    base = BASELINES[base_name](ctx)
    return {"reward": value - base, "value": value, "baseline": base, "parts": parts}


def play_outcome(game: dict, seat: int, cfg: dict) -> float | None:
    """Terminal game reward for `seat`, or None to drop the game."""
    kind = game["end"]["kind"]
    if kind in ("stuck", "rejected", "panic"):
        v = cfg.get("aborted", "drop")
        return None if v == "drop" else float(v)
    if game["winner"] is None:
        return float(cfg.get("draw", 0.0))
    return float(cfg["win"] if game["winner"] == seat else cfg["loss"])


def play_targets(ctx: SeatContext) -> list[dict]:
    cfg = ctx.cfg["play"]
    rows = []
    for match, game in games(ctx.event):
        if ctx.seat not in game["seats"]:
            continue
        p = game["seats"].index(ctx.seat)
        if cfg.get("unit", "game") == "match":
            m = match["winner"]
            reward = cfg.get("draw", 0.0) if m is None else (cfg["win"] if m == ctx.seat else cfg["loss"])
        else:
            reward = play_outcome(game, ctx.seat, cfg)
        if reward is None:
            continue
        opp = game["seats"][1 - p]
        on_play = None if game["first"] is None else game["first"] == ctx.seat
        prior = None
        if cfg.get("baseline", "none") == "deck_aware":
            prior = ctx.model.p_win(ctx.deck, ctx.event["decks"][opp], on_play)
        rows.append({
            "seed": game["seed"],
            "player": p,
            "reward": reward,
            "gamma": cfg.get("gamma", 1.0),
            "lam": cfg.get("lam", 0.95),
            "end": game["end"]["kind"],
            "decisions": sum(1 for d in game["decisions"] if d["p"] == p),
            "opening_p_win": prior,
        })
    return rows
