#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
for g in 61776 62847 63457 61245 65433 65906; do GAME=$g $W/games --include-ignored --nocapture > $F/one-$g.txt 2>&1; done
FILE=$W/genp.jsonl GAME=842 $W/games --include-ignored --nocapture > $F/one-842.txt 2>&1
