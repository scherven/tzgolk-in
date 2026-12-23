#!/bin/bash
F=/private/tmp/claude-501/s/891920145250/scratchpad/fin
(cd $F/../chkW1/tree/mtg; . ../../env.sh; cargo test --release -p mtg-aky --test encoder -- --include-ignored > $F/w2t.txt 2>&1; echo "encoder $?")
$F/q2.sh
