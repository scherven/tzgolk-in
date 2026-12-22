#!/bin/bash
# run.sh OUTDIR BEFORE AFTER: what W6 (floor rules, sure losses, puzzles) was proved with. BEFORE and AFTER: mtg-play from before and after the change in mtg-ai.
R=$(cd "$(dirname "$0")/../../../.." && pwd); O=$1; cd "$R/mtg"
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
# Our rules and phase's on phase's games, with phase's look-aheads; and that a wrong view is noticed.
nice -n 5 target.nosync/release/aky-play check rules --games 1500 --seed 1001 --threads 2 > $O/rules.txt 2> $O/rules.err
cargo test --release -p mtg-aky -j 4 --test rules -- --ignored wrong_is_noticed
# Sure losses: phase says what the positions want. (The other test in there needs the layer.)
cargo test --release -p mtg-aky -j 4 --test doom -- --ignored phase_calls
# mtg-play plays the same games.
mkdir -p $O/before $O/after
bash "$R/experiments/2026-12-22-mtg-engine-switch/code/architect/arenas.sh" "$2" $O/before 1
bash "$R/experiments/2026-12-22-mtg-engine-switch/code/architect/arenas.sh" "$3" $O/after 1
for f in $(ls $O/before); do cmp $O/before/$f $O/after/$f; done   # only spec.json, in "sources"
