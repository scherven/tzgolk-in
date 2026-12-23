#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
SHOW=" " cargo test --release -p mtg-aky --test reader -- --include-ignored --nocapture > $F/w7.txt 2>&1; echo "reader $?"; grep "^error" -A8 $F/w7.txt | head -40
grep "panicked" -A20 $F/w7.txt | cut -c1-400
echo done
