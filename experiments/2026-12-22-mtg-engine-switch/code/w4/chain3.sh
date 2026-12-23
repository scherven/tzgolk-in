#!/bin/bash
# chain3.sh: the program built anew, 20,000 games in parts, then the planted errors
. /private/tmp/claude-501/s/891920145250/scratchpad/w4fin/env.sh
export DECKS=/private/tmp/claude-501/s/891920145250/scratchpad/w4game/decks-clean.jsonl
$W/build.sh 1 > $W/build.log 2>&1; cp $W/aky-play $W/aky-play-big
. $W/env.sh; mkdir -p $W/many
for k in $(seq 0 9); do
  [ -s $W/many/$k.txt ] || { $SL 1 $W/aky-play-big check sound --threads 1 --games 2000 --seed $((200000 + 2000 * k)) > $W/many/$k.part 2>$W/many/$k.err; mv $W/many/$k.part $W/many/$k.txt; }
done
(cd $R && git log --oneline -1 && git archive HEAD mtg/aky mtg/ai mtg/room mtg/Cargo.toml mtg/Cargo.lock mtg/built_from.rs mtg/puzzles selfplay | tar -x -m -C $O/mut) > $W/mutres/from.txt 2>&1
$W/mut.sh none search_names_the_first_copy their_hand_in_my_view decks_swapped seat_knows_the_other_deck starter_always_seat_0 an_unknown_question stops_too_early takes_the_option_before
