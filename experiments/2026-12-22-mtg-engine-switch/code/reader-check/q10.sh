#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
git -C antikythera-layer.nosync rev-parse --short HEAD
cargo test --release -p mtg-aky --lib --test positions --test reader --test tables --no-fail-fast -- --include-ignored > $F/w10.txt 2>&1; echo "tests $?"; grep "^error" -A8 $F/w10.txt | head -40; grep "panicked" -A14 $F/w10.txt | cut -c1-600
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w8.txt 2>&1; echo "built $?"; grep "^error" -A8 $F/w8.txt | head -40
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w8.txt | tail -1)" $W/$n || exit 1; done
cargo build --release -p mtg-aky --bin aky-play > $F/w11.txt 2>&1 && cp target.nosync/release/aky-play $F/aky-play2; echo "aky-play $?"
for s in 60000; do
FROM=$s GAMES=6000 $W/games --include-ignored --nocapture > $F/games-$s.txt 2>&1; echo "games $s $?"
FROM=$s BOARDS=6000 $W/boards --include-ignored --nocapture > $F/boards-$s.txt 2>&1; echo "boards $s $?"
done
$F/q2.sh
echo done
