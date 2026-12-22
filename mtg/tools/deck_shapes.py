"""What a deck may look like: the range of creatures, cheap and expensive spells
and lands that a deck scorer has seen. The builder stays inside it (each card
outside costs it 0.1 logit, and land counts outside are not tried at all:
DeckModel::build in mtg/ai/src/deck_model.rs).

The range comes from our own decks: what 96% of them hold (2nd to 98th
percentile), one card wider on each side. The extra card lets the range move
with the results. Without it the range could only shrink from cycle to cycle,
because the builder never leaves it: in the bridge run's last labels 99% of the
decks had 17 lands. Only the land count has fixed limits.

Until 2026-12-21 every scorer copied the range of 17Lands' decks (10-19
creatures, 6-15 cheap and 0-7 expensive spells, 16-17 lands), so human data
shaped every draft reward, and a set without that data had no range at all.
"""
import numpy as np

DECK = 40
FEATURES = ("creatures", "cheap", "expensive", "lands")
# Every land count in here has its own weight in the scorer (bins <= 15, 16,
# 17, >= 18); beyond, one weight would stand for several counts.
LANDS = (15, 18)


def shape(deck, cards: dict) -> dict:
    """A deck's counts, as deck_model.rs makes them: cheap is mana value <= 2,
    expensive >= 5 (nonland cards); lands include basics."""
    n = dict.fromkeys(FEATURES, 0)
    for c in deck:
        v = cards[c]
        if v.get("land"):
            n["lands"] += 1
            continue
        n["creatures"] += bool(v.get("creature"))
        n["cheap"] += v.get("mv", 0) <= 2
        n["expensive"] += v.get("mv", 0) >= 5
    return n


def allowed(decks, cards: dict) -> dict:
    """The range for a scorer fitted on `decks` ("support" in its file)."""
    s = [shape(d, cards) for d in decks]
    out = {}
    for f in FEATURES:
        lo, hi = (int(np.percentile([n[f] for n in s], q, method=m)) for q, m in ((2, "lower"), (98, "higher")))
        out[f] = [max(lo - 1, 0), hi + 1]
    out["lands"] = [min(max(x, LANDS[0]), LANDS[1]) for x in out["lands"]]
    out["spells"] = [DECK - out["lands"][1], DECK - out["lands"][0]]
    return out
