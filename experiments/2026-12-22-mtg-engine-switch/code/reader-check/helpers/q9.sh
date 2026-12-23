#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
for g in 60332 61954 62748 62975 64468 64499 65351 65569; do GAME=$g $W/games --include-ignored --nocapture > $F/one-$g.txt 2>&1; done
for g in 61456 65509; do GAME=1 SPELL=$g $W/boards --include-ignored --nocapture > $F/one-$g.txt 2>&1; done
cd $W/plant/mtg; PLANT=30 SHOW="a stashed land" cargo test --release -p mtg-aky --test reader -- --include-ignored --nocapture > $F/w9.txt 2>&1; echo "p30 $?"
