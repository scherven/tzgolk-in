cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build && git checkout -q --detach 159ee69814 && export CARGO_TARGET_DIR=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync CARGO_BUILD_JOBS=4 && git log --oneline -1;
F='^test .*FAILED|^error|panicked|test result|^\s+-->|^\s+= note|left:|right:';
echo "=== PARSER"; nice -n 15 cargo test -j 4 -p phase-parser --lib -- --test-threads 4 2>&1 | grep -E "$F" | head -200;
echo "=== PARSER ori detail"; nice -n 15 cargo test -j 4 -p phase-parser --lib ori_tests -- --test-threads 4 2>&1 | grep -vE "^test .* ok$" | cut -c1-6000 | tail -80;
echo "=== ENGINE integration_4 origins"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_4 origins_draft_cards -- --test-threads 4 2>&1 | grep -vE "^test .* ok$|Compiling|Running|^$" | cut -c1-6000 | tail -150;
echo "=== ENGINE integration_3 draft_cards"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_3 draft_cards -- --test-threads 4 2>&1 | grep -vE "^test .* ok$|Compiling|Running|^$" | cut -c1-4000 | tail -120;
echo "=== ENGINE integration_2 confirmed_misparse"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_2 confirmed_misparse -- --test-threads 4 2>&1 | grep -E "$F" | head -60;
echo DONE
