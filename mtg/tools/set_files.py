#!/usr/bin/env python3
"""Where a set's files are: one rule for every tool that takes --set.

usage: python3.12 mtg/tools/set_files.py SET     what there is for a set

SET is a set code (DSK) or a format as MTG_FORMAT writes it (set:DSK,
cube:NAME:LIST). KEY is the code or the cube's name in lower case. In
mtg/data.nosync:

  human/KEY-cards.json        colours, land, creature and mana value of every
                              card. Needed for every set; it comes from the
                              engine, not from human data (`mtg-17l cards`)
  human/KEY-deck-model.json,  17Lands' deck model, decks and pools, and a
  human/KEY-decks.jsonl,      drafter trained on human picks. A yardstick:
  human/KEY-pools.jsonl,      most sets have none, and every tool has to work
  pretrain/KEY-pick/          without them
  bridge/ (FDN),              a bridge run's folder (the run's config may name
  bridge-KEY/ (others)        another)

A missing file of another set is never replaced by FDN's.
"""
import json
import os
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
D = REPO / "mtg/data.nosync"
EXE = ".exe" if os.name == "nt" else ""


def fmt(name: str) -> str:
    """DSK, dsk or set:dsk -> set:DSK; a cube's format stays as it is."""
    return name if name.startswith("cube:") else f"set:{name.removeprefix('set:').upper()}"


def key(name: str) -> str:
    return fmt(name).split(":")[1].lower()


def cards(name: str) -> dict:
    """{card: {"colors", "land", "creature", "mv", "basic"}} of the set."""
    f = D / f"human/{key(name)}-cards.json"
    if not f.exists():
        sys.exit(f"{f} is missing. Make it with:\n  MTG_FORMAT={fmt(name)} mtg/target.nosync/release/mtg-17l{EXE} cards > {f.relative_to(REPO)}")
    return json.loads(f.read_text())


def human(name: str, what: str) -> Path | None:
    """One of the set's 17Lands files ("deck-model.json", "decks.jsonl",
    "pools.jsonl"), or None: the set has no human data here."""
    f = D / f"human/{key(name)}-{what}"
    return f if f.exists() else None


def pick_net(name: str) -> Path | None:
    """The drafter trained on the set's human picks, or None."""
    f = D / f"pretrain/{key(name)}-pick/net.safetensors"
    return f if f.exists() else None


def fill(ap, a, fdn: dict):
    """Options that default to the FDN bridge run's files: for FDN the missing
    ones get those, for another set they have to be given."""
    gone = [k for k in fdn if getattr(a, k) is None]
    if gone and key(a.set) != "fdn":
        ap.error(f"--set {a.set} needs {', '.join('--' + k.replace('_', '-') for k in gone)}: the defaults are FDN's")
    for k in gone:
        setattr(a, k, str(fdn[k]))


def bridge_dir(name: str) -> Path:
    return D / ("bridge" if key(name) == "fdn" else f"bridge-{key(name)}")


def same_set(out: Path, name: str):
    """Stops if a resumable tool's folder holds another set's work: finished
    steps are skipped, so the two would be mixed. OUT/meta.json names the set
    (files from before 2026-12-21 don't: they are FDN's)."""
    f = out / "meta.json"
    was = json.loads(f.read_text()).get("format", "set:FDN") if f.exists() else fmt(name)
    if was != fmt(name):
        sys.exit(f"{out} holds results of {was}, not {fmt(name)}: give another folder")


def env(name: str, **kw) -> dict:
    """This process's environment for a game binary on the set. Decks and
    pools are the set's own or none, whatever the caller's environment holds.
    MTG_DECK_MODEL stays if the caller set it (and must know the set's cards),
    else it is the set's 17Lands model, else none: the binary then values
    cards by the heuristic, as it does when the caller sets it to ""."""
    e = {**os.environ, "MTG_FORMAT": fmt(name)}
    for var, what in (("MTG_HUMAN_DECKS", "decks.jsonl"), ("MTG_HUMAN_POOLS", "pools.jsonl")):
        f = human(name, what)
        e.pop(var, None)
        if f:
            e[var] = str(f)
    f = human(name, "deck-model.json")
    if f:
        e.setdefault("MTG_DECK_MODEL", str(f))
    e.update({k: str(v) for k, v in kw.items()})
    if e.get("MTG_DECK_MODEL"):
        check_model(e["MTG_DECK_MODEL"], name)
    return e


def check_model(path, name: str):
    """Stops if a deck model was fitted on another set. Its weights go by card
    name and an unknown name weighs nothing, so the mistake would show nowhere."""
    w = json.loads(Path(path).read_text())["model"]["weights"]
    mine = [c for c, v in cards(name).items() if not v.get("basic")]
    have = sum(c in w for c in mine)
    if have < 0.5 * len(mine):  # the same limit as DeckModel::load
        sys.exit(f"{path} has weights for {have} of the {len(mine)} cards of {fmt(name)}: a deck model for another set?")


def main():
    name = sys.argv[1]
    d = D / "human"
    print(f"{fmt(name)}: files of '{key(name)}'")
    for f, why in ((d / f"{key(name)}-cards.json", "needed"), (d / f"{key(name)}-deck-model.json", "yardstick"),
                   (d / f"{key(name)}-decks.jsonl", "yardstick"), (d / f"{key(name)}-pools.jsonl", "yardstick"),
                   (D / f"pretrain/{key(name)}-pick/net.safetensors", "yardstick"), (bridge_dir(name) / "s-current.json", "made by a bridge run")):
        print(f"  {'there  ' if f.exists() else 'missing'}  {f.relative_to(REPO)}  ({why})")


if __name__ == "__main__":
    main() if len(sys.argv) == 2 else sys.exit(__doc__)
