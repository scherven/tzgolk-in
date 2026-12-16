"""Reading `room run` event records (one JSON object per line).

Kept dependency-free so every other script can import it.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Iterator

BASICS = {"Plains", "Island", "Swamp", "Mountain", "Forest"}


def read_events(*paths: str | Path) -> Iterator[dict]:
    """Yield every event record; a line cut off by an interrupted run is skipped."""
    for path in paths:
        with open(path) as f:
            for i, line in enumerate(f, 1):
                line = line.strip()
                if not line:
                    continue
                try:
                    yield json.loads(line)
                except json.JSONDecodeError as e:
                    print(f"{path}:{i}: skipping unreadable line ({e})", file=sys.stderr)


def games(event: dict) -> Iterator[tuple[dict, dict]]:
    """(match, game) for every game of an event, in play order."""
    for match in event["matches"]:
        for game in match["games"]:
            yield match, game


def deck_id(event: dict, seat: int) -> str:
    """Stable id of a submitted deck: run-unique (room, seat)."""
    return f"{event['room']}:{seat}"
