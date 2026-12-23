#!/bin/bash
F=/private/tmp/claude-501/s/891920145250/scratchpad/fin
$F/w1a.sh; (cd $F/../chkW1/tree/mtg; . ../../env.sh; RUST_MIN_STACK=67108864 cargo test --release -p mtg-aky --test reader -- --include-ignored > $F/w1b.txt 2>&1; echo "reader $?")
$F/w2b.sh
