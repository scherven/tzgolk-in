#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
FROM=40000 GAMES=3000 $W/games --include-ignored --nocapture > $F/games-40000.txt 2>&1; echo "games $?"
FROM=40000 BOARDS=4000 $W/boards --include-ignored --nocapture > $F/boards-40000.txt 2>&1; echo "boards $?"
GAMES=600 python3 $W/plant.py run $W/plant/mtg $W/plant.jsonl; echo "done $?"
