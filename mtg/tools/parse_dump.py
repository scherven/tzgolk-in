#!/usr/bin/env python3
"""Dump phase's parsed program for every card of a set, next to its Oracle text,
for a by-hand (or by-agent) audit of misparses that phase's coverage misses.

usage: python3 mtg/tools/parse_dump.py SET OUT_DIR [--chunks N] [--card-data PATH]

Reads phase's card-data.json (what the engine runs) and coverage-data.json
(phase's own verdict) and the set's draftable cards from draft-pools.json
(every pack sheet except basics, lands and foils). Writes OUT_DIR/chunk-K.txt,
one block per card face: rarity, phase's verdict, Oracle text, then one line per
keyword / ability / trigger / static / replacement as compact JSON with nulls and
false values dropped.
"""
import argparse
import json
from pathlib import Path

MTG = Path(__file__).resolve().parents[1]


def faces_of(card_data):
    out = {}

    def walk(v):
        if isinstance(v, dict):
            if isinstance(v.get('name'), str) and 'oracle_text' in v:
                out.setdefault(v['name'], v)
            for x in v.values():
                walk(x)
        elif isinstance(v, list):
            for x in v:
                walk(x)
    walk(card_data)
    return out


def clean(v):
    if isinstance(v, dict):
        return {k: clean(x) for k, x in v.items() if x not in (None, False, [], {}, "") and k != 'target_prompt'}
    if isinstance(v, list):
        return [clean(x) for x in v]
    return v


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('set')
    ap.add_argument('out', type=Path)
    ap.add_argument('--chunks', type=int, default=4)
    ap.add_argument('--card-data', type=Path, default=MTG / 'phase.nosync/data/card-data.json')
    ap.add_argument('--coverage', type=Path, default=MTG / 'phase.nosync/data/coverage-data.json')
    a = ap.parse_args()
    pool = json.load(open(MTG / 'data.nosync/draft-pools.json'))[a.set.lower()]
    cards = {}
    for sh, s in pool['sheets'].items():
        if sh in ('basic', 'land', 'foil', 'foilLand'):
            continue
        for c in s['cards']:
            if 'Basic Land' not in c.get('type_line', ''):
                cards[c['name']] = c['rarity']
    faces = faces_of(json.load(open(a.card_data)))
    verdict = {e['card_name']: e for e in json.load(open(a.coverage))['cards']}
    blocks = []
    for name in sorted(cards):
        for face in name.split(' // '):
            f, v = faces.get(face), verdict.get(face, {})
            lines = [f"===== {face}  [{cards[name]}]  phase: {'supported' if v.get('supported') else 'GAPS ' + str(v.get('gap_count'))}"]
            if f is None:
                lines.append("  NOT IN card-data.json")
            else:
                ct = f.get('card_type') or {}
                lines.append(f"  TYPE: {' '.join(ct.get('supertypes', []) + ct.get('core_types', []))} — {' '.join(ct.get('subtypes', []))}"
                             f"  P/T {f.get('power')}/{f.get('toughness')}  loyalty {f.get('loyalty')}")
                lines.append("  ORACLE: " + (f.get('oracle_text') or '').replace("\n", " | "))
                for k in ('keywords', 'abilities', 'triggers', 'static_abilities', 'replacements', 'casting_options',
                          'casting_restrictions', 'additional_cost', 'modal'):
                    val = f.get(k)
                    items = val if isinstance(val, list) else ([val] if val else [])
                    for i, x in enumerate(items):
                        lines.append(f"  {k}[{i}] " + json.dumps(clean(x), separators=(',', ':'), ensure_ascii=False))
            blocks.append("\n".join(lines))
    a.out.mkdir(parents=True, exist_ok=True)
    n = -(-len(blocks) // a.chunks)
    for k in range(a.chunks):
        (a.out / f"chunk-{k + 1}.txt").write_text("\n\n".join(blocks[k * n:(k + 1) * n]) + "\n")
    print(f"{len(cards)} cards, {len(blocks)} faces -> {a.chunks} chunks in {a.out}")


if __name__ == '__main__':
    main()
