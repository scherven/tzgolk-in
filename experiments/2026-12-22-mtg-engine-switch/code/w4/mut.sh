#!/bin/bash
export DECKS=/private/tmp/claude-501/s/891920145250/scratchpad/w4game/decks-clean.jsonl
. /private/tmp/claude-501/s/891920145250/scratchpad/w4fin/env.sh
cd $O/mut/mtg
exec $SL 1 python3 $W/mutants.py $O/mut $W/mutres "$@" > $W/mutres/log.txt 2>&1
