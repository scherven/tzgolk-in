#!/bin/bash
# arenas.sh BIN OUTDIR [THREADS]: arenas with fixed seeds, spec and entities, to show that two builds of mtg-play play the same games. With THREADS=1 the logs of equal builds are equal byte for byte; with more, only the order of the games differs.
R=$(cd "$(dirname "$0")/../../../.." && pwd)
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$R/mtg/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$R/mtg/data.nosync/human/fdn-deck-model.json MTG_PHASE=$R/mtg/phase.nosync
export MTG_MAX_GAME_SECS=1000 MTG_MAX_THINKING_SECS=1000 MTG_FLOOR_QUICK=1
B=$1; O=$2
$B spec > $O/spec.json
$B entities $O/entities.f32
nice -n 5 $B arena --a bot:heuristic --b random --deals 40 --threads ${3:-4} --seed 77 --quiet --results $O/hr.jsonl --log $O/hr.bin.zst > $O/hr.txt
nice -n 5 $B arena --a bot:floor --b bot:floor_random --deals 20 --threads ${3:-4} --seed 78 --quiet --results $O/ff.jsonl --log $O/ff.bin.zst > $O/ff.txt
$B stats --log $O/hr.bin.zst > $O/hr-stats.jsonl
$B stats --log $O/ff.bin.zst > $O/ff-stats.jsonl

echo done
