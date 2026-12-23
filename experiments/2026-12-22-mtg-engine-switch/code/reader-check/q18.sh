#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w18.txt 2>&1; echo "built $?"; grep "^error\|^warning: unu" -A8 $F/w18.txt | head -40; grep -q "^error" $F/w18.txt && exit
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w18.txt | tail -1)" $W/$n || exit 1; done
for g in 45746; do GAME=$g $W/games --include-ignored --nocapture > $F/two-$g.txt 2>&1; echo "$g $?"; grep "left over" $F/two-$g.txt | tail -3;  sed -n '/^thread/,/^note/p' $F/two-$g.txt | cut -c1-300; grep "rules:" $F/two-$g.txt; done
echo first
FROM=80000 GAMES=6000 $W/games --include-ignored --nocapture > $F/games-80000.txt 2>&1; echo "games $?"
FROM=80000 BOARDS=3000 $W/boards --include-ignored --nocapture > $F/boards-80000.txt 2>&1; echo "boards $?"
echo done
