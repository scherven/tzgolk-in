cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build && git checkout -q --detach 7e22451d92 && export CARGO_TARGET_DIR=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync CARGO_BUILD_JOBS=4 && git log --oneline -1;
F='^test .*FAILED|^error|panicked|test result|^\s+-->|^\s+= note|left:|right:';
echo "=== PARSER"; nice -n 15 cargo test -j 4 -p phase-parser --lib -- --test-threads 4 2>&1 | grep -E "$F" | head -200;
echo "=== PARSER ori detail"; nice -n 15 cargo test -j 4 -p phase-parser --lib ori_tests -- --test-threads 4 2>&1 | grep -vE "^test .* ok$" | tail -80;
echo "=== AST"; nice -n 15 cargo test -j 4 -p phase-ast -- --test-threads 4 2>&1 | grep -E "$F" | head -60;
echo "=== ENGINE lib mana restriction"; nice -n 15 cargo test -j 4 -p phase-engine --lib restriction_chosen_creature_type -- --test-threads 4 2>&1 | grep -E "^test |$F" | head -60;
echo "=== ENGINE integration_4 origins"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_4 origins_draft_cards -- --test-threads 4 2>&1 | grep -vE "^test .* ok$|Compiling|Running|^$" | tail -120;
echo "=== ENGINE integration_3 foundations+duskmourn"; nice -n 15 cargo test -j 4 -p phase-engine --test integration_3 draft_cards -- --test-threads 4 2>&1 | grep -vE "^test .* ok$|Compiling|Running|^$" | tail -120;
echo DONE
