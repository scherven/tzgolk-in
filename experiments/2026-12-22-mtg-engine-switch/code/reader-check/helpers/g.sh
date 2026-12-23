W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; . $W/env.sh
cargo test --release -p mtg-aky -j 4 --test games --no-run 2>&1 | grep -v "Compiling\|can't say" | head -60
T=$(ls -t target.nosync/release/build/mtg-aky/*/out/games-* | grep -v '\.d$' | head -1); cp $T $W/games
