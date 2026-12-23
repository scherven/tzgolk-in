W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; . $W/env.sh
cargo test --release -p mtg-aky -j 4 --test games --test boards --no-run 2>&1 | grep "^error\|^warning: unus" -A9
for t in games boards; do cp $(ls -t target.nosync/release/build/mtg-aky/*/out/$t-* | grep -v "\.d$" | head -1) $W/$t; done
