#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
cargo test --release -p mtg-aky --lib --test positions --test reader --test tables --test reading --test games --test boards --test encoder --no-fail-fast -- --include-ignored > $F/w20.txt 2>&1; echo "tests $?"; grep "^error\|^warning: unu" -A8 $F/w20.txt | head -40; grep "^test result\|panicked\|FAILED" $F/w20.txt
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w18.txt 2>&1
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w18.txt | tail -1)" $W/$n || exit 1; done
for g in 81492 82105 82317 83846 41163 60332; do GAME=$g $W/games --include-ignored --nocapture > $F/two-$g.txt 2>&1; echo "$g $?"; grep "rules:" $F/two-$g.txt; done
echo done
