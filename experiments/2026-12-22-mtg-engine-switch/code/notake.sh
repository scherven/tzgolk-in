#!/bin/bash
# notake.sh: the old net against the floor on phase, taking casts back forbidden, on the deals of whole.py's "net" pair.
# A part's file appears when it is done; finished parts are skipped.
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; W=$R/mtg/data.nosync/engines/whole; cd $R/mtg
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$W/decks-clean.jsonl MTG_DECK_MODEL=$R/mtg/data.nosync/human/fdn-deck-model.json MTG_FLOOR_QUICK=0 MTG_MAX_GAME_SECS=1000 MTG_MAX_THINKING_SECS=1000
part() { # NAME SEED GAMES ENGINE TAKE_BACK
  [ -f $W/notake/$1.json ] && return
  python3 tools/slots.py 1 $W/notake/aky-play check games --games $3 --seed $2 --threads 1 --engine $4 --take-back $5 --a "net:$R/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors^4@1" --b bot:floor > $W/notake/$1.part 2> $W/notake/$1.err && mv $W/notake/$1.part $W/notake/$1.json
}
(part no-0 6000000 500 phase no; part no-3 6001500 500 phase no) &
(part no-1 6000500 500 phase no; part no-4 6002000 500 phase no) &
(part no-2 6001000 500 phase no; part no-5 6002500 500 phase no) &
(part yes-0 6000000 500 phase yes; part aky-0 6000000 500 aky yes) &   # must repeat whole.py's first parts
wait
