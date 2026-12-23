#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
export RUST_MIN_STACK=67108864
cargo test --release -p mtg-aky --no-fail-fast --lib --test positions --test reader --test tables -- --include-ignored > $F/w1a.txt 2>&1; echo "tests $?"
cargo test --release -p mtg-aky --test games --test boards --no-run > $F/w1a2.txt 2>&1; echo "games built $?"
for t in games boards; do cp $(ls -t target.nosync/release/build/mtg-aky/*/out/$t-* | grep -v "\.d$" | head -1) $W/$t; done
cargo build --release -p mtg-aky --bin aky-play > $F/w1a3.txt 2>&1; echo "aky-play built $?"
cp target.nosync/release/aky-play $F/aky-play
echo done
