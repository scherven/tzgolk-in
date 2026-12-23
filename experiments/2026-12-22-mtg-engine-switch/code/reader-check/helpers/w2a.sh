#!/bin/bash
S=/private/tmp/claude-501/s/891920145250/scratchpad/w2check
F=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/fdn-decks.jsonl
$S/enc.sh FDN $F $S/repo2 check encoder --games 500 --seed 102000 --threads 2 --bend 1 > $S/big2/fdn-human-plain-102000.json 2>$S/big2/a.err; echo "102000 exit $?"
$S/enc.sh DSK $S/dsk-decks.jsonl $S/repo2 check encoder --games 500 --seed 160000 --threads 2 --bend 1 --styles 1 > $S/big2/dsk-styles-160000.json 2>$S/big2/b.err; echo "160000 exit $?"
$S/enc.sh FDN $F $S/repo2 check golden --games 400 --threads 2 2>/dev/null | tail -1
