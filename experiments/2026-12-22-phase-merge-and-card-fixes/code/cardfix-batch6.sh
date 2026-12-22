cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build && git checkout -q --detach 0526f22532 && export CARGO_TARGET_DIR=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync CARGO_BUILD_JOBS=4 && git log --oneline -1;
F='^test .*FAILED|^error|panicked|test result|left:|right:|^     Running';
echo "=== PARSER"; nice -n 15 cargo test -j 4 -p phase-parser --lib -- --test-threads 4 2>&1 | grep -E "^test .*FAILED|panicked|test result|left:|right:" | cut -c1-3000 | head -100;
echo "=== ENGINE integration_4 origins"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_4 origins_draft_cards -- --test-threads 4 2>&1 | grep -E "^test .*FAILED|panicked|test result|left:|right:" | cut -c1-3000 | tail -40;
echo "=== GEN CARD DATA"; MTGJSON_SKIP_REFRESH=1 nice -n 15 ./scripts/gen-card-data.sh > /private/tmp/claude-501/s/619014157578/scratchpad/cardfix-gen6.log 2>&1; echo "gen rc=$?"; grep -E "^Coverage:|Generated client/public/card-data.json" /private/tmp/claude-501/s/619014157578/scratchpad/cardfix-gen6.log;
echo "=== COVERAGE"; python3 /private/tmp/claude-501/s/619014157578/scratchpad/setcov.py /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build/client/public ORI FDN DSK;
echo "=== WORKSPACE"; nice -n 15 cargo test -j 4 --workspace --no-fail-fast -- --test-threads 4 > /private/tmp/claude-501/s/619014157578/scratchpad/cardfix-ws.log 2>&1; echo "ws rc=$?"; grep -E "$F" /private/tmp/claude-501/s/619014157578/scratchpad/cardfix-ws.log | grep -vE "test result: ok\. 0 passed" | cut -c1-400 | tail -300;
echo DONE
