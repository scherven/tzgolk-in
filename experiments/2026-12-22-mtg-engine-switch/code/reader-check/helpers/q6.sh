#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w6.txt 2>&1; echo "built $?"; grep "^error" -A8 $F/w6.txt | head -40
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w6.txt | tail -1)" $W/$n || exit 1; done
for g in 41241 41311 42954; do GAME=$g $W/games --include-ignored --nocapture > $F/one-$g.txt 2>&1; echo "$g $?"; done
SPELL=43690 $W/boards --include-ignored --nocapture > $F/one-43690.txt 2>&1; echo "43690 $?"
echo done
