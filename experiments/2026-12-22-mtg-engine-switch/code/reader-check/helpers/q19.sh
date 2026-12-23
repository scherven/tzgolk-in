#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
for g in 81492 82317 83846 82105; do GAME=$g $F/games-bin --include-ignored --nocapture > $F/two-$g.txt 2>&1; done
