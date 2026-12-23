#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh; cd $W/tree/mtg
git -C antikythera-layer.nosync rev-parse --short HEAD
cargo test --release -p mtg-aky --lib --test positions --test reader --test tables --no-fail-fast -- --include-ignored > $F/w10.txt 2>&1; echo "tests $?"; grep "^error" -A8 $F/w10.txt | head -40; grep "panicked" -A14 $F/w10.txt | cut -c1-600
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w8.txt 2>&1; echo "built $?"; grep "^error" -A8 $F/w8.txt | head -40
for n in games boards; do cp "$(grep -o "target.nosync/[^)]*/$n-[0-9a-f]*" $F/w8.txt | tail -1)" $W/$n || exit 1; done
cargo build --release -p mtg-aky --bin aky-play > $F/w11.txt 2>&1 && cp target.nosync/release/aky-play $F/aky-play2; echo "aky-play $?"
FROM=60000 GAMES=6000 $W/games --include-ignored --nocapture > $F/games-60000.txt 2>&1; echo "games $?"
FROM=60000 BOARDS=6000 $W/boards --include-ignored --nocapture > $F/boards-60000.txt 2>&1; echo "boards $?"
$F/q2.sh
S=$F/../w2check; D=$W/tree/mtg/data.nosync/human/fdn-decks.jsonl
$S/enc.sh FDN $D $F/aky-play2 check encoder --threads 2 --games 500 --seed 200000 --bend 1 --styles 1 2>/dev/null > $F/runs/fdn-merged-200000.json; echo "enc $?"
$S/enc.sh DSK $S/dsk-decks.jsonl $F/aky-play2 check encoder --threads 2 --games 500 --seed 210000 --bend 1 --styles 1 2>/dev/null > $F/runs/dsk-merged-210000.json; echo "enc $?"
cd $W/tree/mtg; cargo test --release -p mtg-aky --test encoder -- --include-ignored 2>&1 | grep "^test"
echo done
