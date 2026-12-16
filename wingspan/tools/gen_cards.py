#!/usr/bin/env python3
"""Generate src/data/cards.rs from the local wingsearch JSON (reference/, gitignored).

Only numeric/structural card data is emitted: names, set, points, costs, habitats,
nests, egg limits, wingspans, flags. No power, flavor, or rules text (licensing:
see DESIGN.md §5). Power behaviour lives in hand-written src/data/powers.rs.

Run:  python3 -I tools/gen_cards.py   (from wingspan/)
Every assumption about the source is asserted; a surprise fails loudly.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SRC = os.path.join(ROOT, "reference", "wingsearch")
OUT = os.path.join(ROOT, "src", "data", "cards.rs")

# Order fixes the dense CardId: core first, so core ids are 0..180 forever.
SETS = ["core", "european", "oceania", "asia", "americas",
        "promoUS", "promoCA", "promoUK", "promoNZ", "promoEurope", "promoAsia"]
SET_VARIANT = {"core": "Core", "european": "European", "oceania": "Oceania", "asia": "Asia",
               "americas": "Americas", "promoUS": "PromoUs", "promoCA": "PromoCa",
               "promoUK": "PromoUk", "promoNZ": "PromoNz", "promoEurope": "PromoEurope",
               "promoAsia": "PromoAsia"}
FOODS = ["Invertebrate", "Seed", "Fish", "Fruit", "Rodent", "Nectar"]
HABITATS = ["Forest", "Grassland", "Wetland"]
NESTS = {"platform": "Platform", "bowl": "Bowl", "cavity": "Cavity", "ground": "Ground",
         "wild": "Wild", "none": "NoNest"}
COLORS = {"brown": "Brown", "white": "White", "pink": "Pink", "teal": "Teal",
          "yellow": "Yellow", None: "NoPower"}
BEAKS = {"L": "Left", "R": "Right", "LR": "Both", "LL": "LeftLeft", "N": "NoBeak"}
CONTINENTS = ["North America", "Central America", "South America", "Europe", "Asia",
              "Africa", "Oceania"]
# Bonus-card qualification columns. The order is the bit index in `bonus_mask`,
# and must match `BonusFlag` in src/data/mod.rs (asserted by a Rust test via the
# BONUS_FLAG_NAMES table emitted below).
BONUS_COLS = ["Anatomist", "Backyard Birder", "Bird Bander", "Bird Counter", "Bird Feeder",
              "Cartographer", "Diet Specialist", "Enclosure Builder",
              "Endangered Species Protector", "Falconer", "Fishery Manager",
              "Food Web Expert", "Forester", "Historian", "Large Bird Specialist",
              "Nest Box Builder", "Omnivore Expert", "Passerine Specialist", "Photographer",
              "Platform Builder", "Prairie Manager", "Rodentologist",
              "Small Clutch Specialist", "Viticulturalist", "Wetland Scientist",
              "Wildlife Gardener"]


# Bonus-flag corrections where a higher source overrides wingsearch's column
# (RULES-ASIA §AS-1.7): (bird, column) -> qualifies?
FLAG_OVERRIDES = {
    # WS_Asia_Appendix p.2: "Coppersmith Barbet does not qualify for the
    # Photographer card."
    ("Coppersmith Barbet", "Photographer"): False,
    # WS_Asia_Appendix p.2: Azure Tit, Willow Tit and White-Browed
    # Tit-Warbler do not qualify for Anatomist ([DECISION] A2).
    ("White-Browed Tit-Warbler", "Anatomist"): False,
    # B:Desert Wheatear 20240909: counts for Anatomist ("ear").
    ("Desert Wheatear", "Anatomist"): True,
}

# Beak corrections where a higher source overrides wingsearch's column.
BEAK_OVERRIDES = {
    # WS-Fan_Rules_USA p.1: American Wigeon counts as both a left-beaked and
    # a right-beaked bird (RULES-PROMOS §PR-1.7).
    "American Wigeon": "LR",
}


def x(v):
    assert v in (None, "X"), v
    return v == "X"


def num(v):
    if v is None:
        return 0
    assert float(v) == int(v), v
    return int(v)


def rust_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


# Hummingbird groups in the order of the track's columns (AE p.3, p.5).
HUM_GROUPS = ["bees & mountaingems", "brilliants & coquettes", "emeralds", "mangoes",
              "topazes, jacobins, & hermits"]
HUM_BENEFITS = {"card": "Card", "nectar": "Nectar", "egg": "Egg", "row": "Row", "advance": "Advance"}


def hummingbirds():
    """The 40 Americas hummingbird cards (hummingbirds.json): not bird cards,
    a table of their own (RULES-AMERICAS §AM-2)."""
    hs = json.load(open(os.path.join(SRC, "hummingbirds.json"), encoding="utf-8"))
    hs.sort(key=lambda h: h["Common name"])
    assert len(hs) == 40
    rows = []
    for h in hs:
        assert h["CardType"] == "Hummingbird" and h["Set"] == "americas"
        # Fixed characteristics (AE p.6): 0 points, no nest, egg limit 0, all
        # habitats, no food cost, white with no power.
        assert h["Victory points"] == 0 and h["Nest type"] == "none" and h["Egg limit"] == 0
        assert h["Total food cost"] == 0 and h["Color"] == "white" and h["Wingspan"] == 0
        assert all(x(h[k]) for k in HABITATS)
        bonus = sum(1 << i for i, c in enumerate(BONUS_COLS) if c in h and x(h[c]))
        rows.append(
            f"    HumDef {{ ws_id: {h['id']}, name: {rust_str(h['Common name'])}, "
            f"group: {HUM_GROUPS.index(h['Group'])}, benefit: HumBenefit::{HUM_BENEFITS[h['Benefit']]}, "
            f"beak: Beak::{BEAKS[h['Beak direction']]}, bonus_mask: {bonus} }},")
    out = [f"pub const N_HUM: usize = {len(rows)};\n",
           "/// The hummingbird cards (hummingbirds.json), by name.",
           "pub static HUMMINGBIRDS: [HumDef; N_HUM] = ["]
    out += rows
    out.append("];")
    return out


def main():
    birds = json.load(open(os.path.join(SRC, "master.json"), encoding="utf-8"))
    cols = set(k for b in birds for k in b)
    for c in BONUS_COLS + FOODS + HABITATS + CONTINENTS:
        assert c in cols, f"missing column {c}"
    unknown_sets = {b["Set"] for b in birds} - set(SETS)
    assert not unknown_sets, unknown_sets
    birds.sort(key=lambda b: (SETS.index(b["Set"]), b["Common name"]))
    assert sum(b["Set"] == "core" for b in birds) == 180

    rows = []
    names = set()
    for b in birds:
        assert b["CardType"] == "Bird"
        name = b["Common name"].replace("’", "'")
        assert name not in names, name
        names.add(name)
        food = [num(b[f]) for f in FOODS]
        wild = num(b["Wild (food)"])
        # Seven Americas birds mark their one-of cost with "X" instead of "/";
        # Total food cost == 1 confirms the meaning (RULES-AMERICAS §AM-1.8,
        # [DECISION] M2: read as "/", the printed cards are not available).
        assert b["/ (food cost)"] in (None, "/", "X")
        assert b["/ (food cost)"] != "X" or b["Set"] == "americas", name
        is_or = b["/ (food cost)"] in ("/", "X")
        if is_or:
            # "/" costs are one-of-the-listed foods; we rely on each count being 1.
            assert all(v in (0, 1) for v in food) and sum(food) >= 2, (name, food, wild)
        total = num(b["Total food cost"])
        expect = 1 if is_or else sum(food) + wild
        if sum(food) + wild == 0:
            expect = 0
        assert total == expect, (name, total, expect, food, wild)
        hab = sum(1 << i for i, h in enumerate(HABITATS) if x(b[h]))
        assert hab, name
        ws = b["Wingspan"]
        wingspan = 0 if ws == "*" else int(ws)
        assert wingspan > 0 or ws == "*", name
        cont = sum(1 << i for i, c in enumerate(CONTINENTS) if x(b[c]))
        bonus = sum(1 << i for i, c in enumerate(BONUS_COLS) if FLAG_OVERRIDES.get((name, c), x(b[c])))
        points = num(b["Victory points"])
        rows.append(
            f"    BirdDef {{ ws_id: {b['id']}, name: {rust_str(name)}, set: Set::{SET_VARIANT[b['Set']]}, "
            f"points: {points}, nest: Nest::{NESTS[b['Nest type']]}, egg_limit: {num(b['Egg limit'])}, "
            f"wingspan: {wingspan}, habitats: {hab}, "
            f"cost: Cost {{ food: {food}, wild: {wild}, either: {str(is_or).lower()}, "
            f"alt: {str(b['* (food cost)'] is not None).lower()} }}, "
            f"color: PowerColor::{COLORS[b['Color']]}, predator: {str(x(b['Predator'])).lower()}, "
            f"flocking: {str(x(b['Flocking'])).lower()}, bonus_power: {str(x(b['Bonus card'])).lower()}, "
            f"beak: Beak::{BEAKS[BEAK_OVERRIDES.get(name, b['Beak direction'])]}, swift_start: {str(x(b['Swift Start'])).lower()}, "
            f"continents: {cont}, bonus_mask: {bonus} }},")

    out = []
    out.append("// @generated by tools/gen_cards.py from reference/wingsearch/master.json.")
    out.append("// Do not edit by hand. Numeric/structural data only (DESIGN.md §5).")
    out.append("use super::*;\n")
    out.append(f"pub const N_BIRDS: usize = {len(rows)};")
    out.append(f"pub const N_CORE_BIRDS: usize = 180;\n")
    out.append("/// Column order of `BirdDef::bonus_mask` bits.")
    out.append(f"pub const BONUS_FLAG_NAMES: [&str; {len(BONUS_COLS)}] = [")
    out += [f"    {rust_str(c)}," for c in BONUS_COLS]
    out.append("];\n")
    out.append("pub static BIRDS: [BirdDef; N_BIRDS] = [")
    out += rows
    out.append("];\n")
    out += hummingbirds()
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("\n".join(out) + "\n")
    print(f"wrote {OUT}: {len(rows)} birds", file=sys.stderr)


if __name__ == "__main__":
    main()
