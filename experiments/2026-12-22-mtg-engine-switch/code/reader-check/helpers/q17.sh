#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
for g in 41163 43614 44208 44213 44695 44738 45746; do GAME=$g $W/games --include-ignored --nocapture > $F/one-$g.txt 2>&1; done
echo done
