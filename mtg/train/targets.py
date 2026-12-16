"""Per-decision training targets from event records (REWARDS.md §2–5).

Given event records and a fitted deck model (deck_strength.py), writes one
JSON line per seat per event:

    {room, seat, agent,
     deck_S,                    # S(D) of the submitted deck: build reward
     pool_S_star,               # S*(P) estimate: best deck the pool can make
     build_advantage,           # S(D) − S*(P)
     draft_return,              # G = S*(P_final), shared by every pick
     pick_shaping: [...],       # Φ(P_{t+1}) − Φ(P_t), potential-based
     games: [{seed, player, reward, opening_p_win}]   # ±1 per game, plus the
                                                      # deck-aware baseline prior
     match_win_rate}            # raw event outcome, for evaluation only

S*(P) and Φ(P) use the linear model's greedy build: the best 23 non-land
cards of the pool by weight plus 17 lands. That is the stand-in until the
builder net exists; the target definitions do not change when it does.
"""

from __future__ import annotations

import argparse
import json
import signal
import sys
from pathlib import Path

from deck_strength import DeckModel
from events import BASICS, games, read_events

SPELLS = 23
LANDS = 17


def greedy_deck(pool: list[str], model: DeckModel) -> list[str]:
    spells = sorted((c for c in pool if c not in BASICS), key=lambda c: -model.s([c]))
    deck = spells[:SPELLS]
    return deck + ["Plains"] * (LANDS + SPELLS - len(deck))  # land count is what matters to the linear model


def potential(pool: list[str], model: DeckModel, field: list[float]) -> float:
    """Φ(P): S of the best deck the partial pool could make with free filler."""
    return model.strength(greedy_deck(pool, model), field)


def main():
    signal.signal(signal.SIGINT, lambda *_: sys.exit("interrupted; partial output kept"))
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("events", nargs="+")
    ap.add_argument("--model", required=True, help="deck_strength.py output")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    fitted = json.loads(Path(args.model).read_text())
    model = DeckModel.from_json(fitted["model"])
    field = [v["s"] for v in fitted["decks"].values()]

    n = 0
    with open(args.out, "w") as out:
        for event in read_events(*args.events):
            win_rates = []
            for st in event["standings"]:
                played = st["match_wins"] + st["match_losses"] + st["match_draws"]
                win_rates.append((st["match_wins"] + 0.5 * st["match_draws"]) / played if played else 0.5)
            for seat, deck in enumerate(event["decks"]):
                pool = [p["card"] for p in event["picks"][seat]]
                s_deck = model.strength(deck, field)
                s_star = potential(pool, model, field)
                phis, partial = [potential([], model, field)], []
                for card in pool:
                    partial.append(card)
                    phis.append(potential(partial, model, field))
                game_rows = []
                for _, game in games(event):
                    if seat not in game["seats"]:
                        continue
                    p = game["seats"].index(seat)
                    opp = game["seats"][1 - p]
                    reward = 0 if game["winner"] is None else (1 if game["winner"] == seat else -1)
                    on_play = None if game["first"] is None else game["first"] == seat
                    game_rows.append({
                        "seed": game["seed"],
                        "player": p,
                        "reward": reward,
                        "end": game["end"]["kind"],
                        "decisions": sum(1 for d in game["decisions"] if d["p"] == p),
                        # Deck-aware prior for V_play at game start (REWARDS.md §2).
                        "opening_p_win": model.p_win(deck, event["decks"][opp], on_play),
                    })
                row = {
                    "room": event["room"],
                    "seat": seat,
                    "agent": event["agents"][seat],
                    "deck_S": s_deck,
                    "pool_S_star": s_star,
                    "build_advantage": s_deck - s_star,
                    "draft_return": s_star,
                    "pick_shaping": [b - a for a, b in zip(phis, phis[1:])],
                    "games": game_rows,
                    "match_win_rate": win_rates[seat],
                }
                out.write(json.dumps(row) + "\n")
                n += 1
    print(f"wrote {n} seat rows to {args.out}")


if __name__ == "__main__":
    main()
