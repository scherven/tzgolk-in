#!/bin/bash
# The harness's new names for eight games; all 9,000 again; then the planted errors that are left.
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w4.txt 2>&1; echo "built $?"; grep "^error" -A8 $F/w4.txt | head -40
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w4.txt | tail -1)" $W/$n || exit 1; done
$F/q2.sh
cp $W/tree/mtg/aky/tests/walk/both.rs $W/plant/mtg/aky/tests/walk/both.rs
for f in boards games reader reading; do cp $W/tree/mtg/aky/tests/$f.rs $W/plant/mtg/aky/tests/$f.rs; done
echo done
