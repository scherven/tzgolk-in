cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build && git checkout -q --detach 4c1efa8925 && export CARGO_TARGET_DIR=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync CARGO_BUILD_JOBS=4 && git log --oneline -1;
F='^test .*FAILED|^error|panicked|test result|^\s+-->|^\s+= note|left:|right:';
echo "=== PARSER"; nice -n 15 cargo test -j 4 -p phase-parser --lib -- --test-threads 4 2>&1 | grep -E "$F" | cut -c1-3000 | head -200;
echo "=== PARSER ori detail"; nice -n 15 cargo test -j 4 -p phase-parser --lib ori_tests -- --test-threads 4 2>&1 | grep -vE "^test .* ok$" | cut -c1-6000 | tail -60;
echo "=== AST"; nice -n 15 cargo test -j 4 -p phase-ast -- --test-threads 4 2>&1 | grep -E "$F" | head -40;
echo "=== ENGINE integration_4 origins"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_4 origins_draft_cards -- --test-threads 4 2>&1 | grep -vE "^test .* ok$|Compiling|Running|^$" | cut -c1-12000 | tail -150;
echo "=== ENGINE integration_3 draft_cards"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_3 draft_cards -- --test-threads 4 2>&1 | grep -E "$F" | cut -c1-3000 | tail -60;
echo "=== ENGINE integration_2 confirmed_misparse"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_2 confirmed_misparse -- --test-threads 4 2>&1 | grep -E "$F" | head -60;
git status --short | head; echo "=== GEN CARD DATA"; MTGJSON_SKIP_REFRESH=1 nice -n 15 ./scripts/gen-card-data.sh > /private/tmp/claude-501/s/619014157578/scratchpad/cardfix-gen.log 2>&1; echo "gen rc=$?"; tail -30 /private/tmp/claude-501/s/619014157578/scratchpad/cardfix-gen.log;
echo "=== COVERAGE"; python3 /private/tmp/claude-501/s/619014157578/scratchpad/setcov.py /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build/client/public ORI FDN DSK;
echo "=== TRACKED CHANGES"; git status --short | head -20;
echo DONE
