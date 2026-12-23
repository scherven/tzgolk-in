#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
cd $W/tree/mtg; cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w8.txt 2>&1; echo "built $?"; grep "^error" -A8 $F/w8.txt | head -40
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w8.txt | tail -1)" $W/$n || exit 1; done
FROM=40000 GAMES=3000 $W/games --include-ignored --nocapture > $F/games-40000.txt 2>&1; echo "games $?"
FROM=40000 BOARDS=4000 $W/boards --include-ignored --nocapture > $F/boards-40000.txt 2>&1; echo "boards $?"
GAMES=600 python3 $W/plant.py run $W/plant/mtg $W/plant.jsonl
FROM=60000 GAMES=6000 $W/games --include-ignored --nocapture > $F/games-60000.txt 2>&1; echo "games $?"
FROM=60000 BOARDS=6000 $W/boards --include-ignored --nocapture > $F/boards-60000.txt 2>&1; echo "boards $?"
echo done
