. /private/tmp/claude-501/s/891920145250/scratchpad/w3check/env.sh
cargo build --release -p mtg-aky --bin aky-play > $W/build-play.txt 2>&1 || tail -20 $W/build-play.txt
cp target.nosync/release/aky-play $W/aky-play
[ -f aky/tests/golden/encoder.jsonl ] || $W/aky-play check golden --games 400 --threads 1 | tail -3
cargo test --release -p mtg-aky --no-fail-fast -- --include-ignored > $W/suite.txt 2>&1
grep -E "^test .*FAILED|^test result|panicked|^error" $W/suite.txt
$W/aky-play check sound --games 200 --seed 1 --threads 1 2>&1 | tail -25
$W/aky-play check leaks --games 60 --seed 5 --threads 1 2>&1 | tail -4
$W/aky-play check replay --games 60 --seed 5 --threads 1 2>&1 | tail -4
