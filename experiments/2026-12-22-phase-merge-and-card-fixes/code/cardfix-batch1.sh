cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build && git checkout -q --detach 194febf4b3 && export CARGO_TARGET_DIR=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync CARGO_BUILD_JOBS=4 && git log --oneline -1;
cargo fmt --all -- --check > /private/tmp/claude-501/s/619014157578/scratchpad/fmt1.diff 2>&1; echo "FMT exit $?";
echo "=== PARSER"; nice -n 15 cargo test -j 4 -p phase-parser --lib -- --test-threads 4 2>&1 | grep -E "^test .*FAILED|^error|^warning: unused|panicked|test result|^\s+-->|^error\[" | head -150;
echo "=== AST"; nice -n 15 cargo test -j 4 -p phase-ast -- --test-threads 4 2>&1 | grep -E "^test .*FAILED|^error|panicked|test result|^\s+-->" | head -60;
echo "=== ENGINE integration_4 origins"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_4 -- --test-threads 4 origins_draft_cards 2>&1 | grep -E "^test |^error|panicked|test result|^\s+-->|assert" | head -150;
echo "=== ENGINE integration_2 misparse"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_2 -- --test-threads 4 confirmed_misparse 2>&1 | grep -E "^test |^error|panicked|test result|^\s+-->" | head -60;
echo DONE
