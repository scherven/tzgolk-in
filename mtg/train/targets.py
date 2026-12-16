"""Per-decision training targets from event records (REWARDS.md §2–5).

What the rewards are is set by rewards.toml (or --config); the terms
themselves live in rewards.py. One JSON line per seat per event:

    {room, seat, agent, config,       # config = hash of the reward config
     pick:  {terminal, terminal_parts, rewards[t], returns[t]},
     build: {reward, value, baseline, parts},
     deck_S, pool_S_star,
     games: [{seed, player, reward, gamma, lam, end, decisions, opening_p_win}]}

Resumable: rows already in --out (same config hash) are skipped, and every
row is flushed as written, so Ctrl-C loses nothing.
"""

from __future__ import annotations

import argparse
import json
import signal
import sys
from pathlib import Path

from deck_strength import DeckModel
from events import read_events
from rewards import SeatContext, build_targets, load_config, pick_targets, play_targets


def field_for(fitted: dict, events_by_room: dict, cfg: dict) -> list[float]:
    spec = cfg["deck_strength"].get("field", "all")
    decks = fitted["decks"]
    if spec == "all":
        return [v["s"] for v in decks.values()]
    if spec.startswith("agent:"):
        want = spec[len("agent:"):]
        out = []
        for key, v in decks.items():
            room, seat = key.rsplit(":", 1)
            event = events_by_room.get(room)
            if event and event["agents"][int(seat)] == want:
                out.append(v["s"])
        if not out:
            sys.exit(f"field '{spec}': no decks by that agent")
        return out
    sys.exit(f"unknown field '{spec}'")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("events", nargs="+")
    ap.add_argument("--model", required=True, help="deck_strength.py output")
    ap.add_argument("--config", help="reward config (default rewards.toml)")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    cfg, digest = load_config(args.config)
    fitted = json.loads(Path(args.model).read_text())
    model = DeckModel.from_json(fitted["model"])
    events = list(read_events(*args.events))
    field = field_for(fitted, {str(e["room"]): e for e in events}, cfg)

    done = set()
    out_path = Path(args.out)
    if out_path.exists():
        for line in out_path.read_text().splitlines():
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            if row.get("config") == digest:
                done.add((row["room"], row["seat"]))
            else:
                sys.exit(f"{out_path} holds targets from another reward config ({row.get('config')}); use a new --out")

    stop = False

    def on_sigint(*_):
        nonlocal stop
        stop = True
        print("\ninterrupt: finishing the current row, then stopping", file=sys.stderr)

    signal.signal(signal.SIGINT, on_sigint)

    n = 0
    with open(out_path, "a") as out:
        for event in events:
            for seat in range(len(event["decks"])):
                if stop:
                    print(f"stopped after {n} new rows; rerun to continue", file=sys.stderr)
                    return
                if (event["room"], seat) in done:
                    continue
                ctx = SeatContext(event, seat, model, field, cfg)
                row = {
                    "room": event["room"],
                    "seat": seat,
                    "agent": event["agents"][seat],
                    "config": digest,
                    "deck_S": ctx.deck_S,
                    "pool_S_star": ctx.pool_S_star,
                    "pick": pick_targets(ctx),
                    "build": build_targets(ctx),
                    "games": play_targets(ctx),
                }
                out.write(json.dumps(row) + "\n")
                out.flush()
                n += 1
    print(f"wrote {n} seat rows to {out_path} (config {digest})")


if __name__ == "__main__":
    main()
