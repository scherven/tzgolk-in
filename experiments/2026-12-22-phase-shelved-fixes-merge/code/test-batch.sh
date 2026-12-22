#!/bin/bash
export PATH=/Library/Frameworks/Python.framework/Versions/3.12/bin:$PATH   # phase calls plain python3; the 3.9 of macOS is too old
# test-batch.sh COMMIT NAME: compile check first (stop if it fails), then parser tests, card data, and the whole workspace.
kill $SSH_AGENT_PID 2>/dev/null
unset MTG_PHASE
# 2 compile jobs and no debug data: the queue stops any compile while more than 12 GB of swap is in use
C=$1; N=$2; R=/Users/simonchervenak/Documents/GitHub/tzgolk-in
HERE=$R/experiments/2026-12-22-phase-shelved-fixes-merge/code
O=$R/mtg/data.nosync/lab/shelved-merge/$N; mkdir -p $O
cd $R/mtg/phase-wt.nosync/ori-build || exit 3
export CARGO_TARGET_DIR=$R/mtg/target.nosync CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=none CARGO_PROFILE_TOOL_DEBUG=none RUSTFLAGS=
# the generated leftovers of the last batch would block the checkout
git checkout -q -- crates/phase-ast/data/mtgjson-vintage crates/engine/tests/fixtures/integration_cards
git checkout -q --detach $C || exit 3
git log --oneline -1; df -h $R | tail -1
rc=0
echo "=== CHECK"; nice -n 15 cargo check -j 2 --workspace --all-targets > $O/check.log 2>&1; r=$?; echo "check rc=$r"
if [ $r -ne 0 ]; then grep -E -A14 "^error" $O/check.log | cut -c1-220 | head -200; echo "DONE rc=$r"; exit $r; fi
echo "=== PARSER"; nice -n 15 cargo test -j 2 -p phase-parser --lib -- --test-threads 4 > $O/parser.log 2>&1; r=$?; echo "parser rc=$r"; [ $r -ne 0 ] && rc=$r
grep -E "FAILED|^test result|overflowed" $O/parser.log | head -40
echo "=== GEN"; MTGJSON_SKIP_REFRESH=1 nice -n 15 ./scripts/gen-card-data.sh > $O/gen.log 2>&1; r=$?; echo "gen rc=$r"
if [ $r -ne 0 ]; then rc=$r; tail -5 $O/gen.log; else
  cp client/public/card-data.json client/public/coverage-data.json $O/
  python3 $HERE/compare-support.py ${BEFORE:?} $O/coverage-data.json || { echo "SUPPORT LOST"; rc=4; }
  python3 scripts/gen-test-fixture.py > $O/fixture.log 2>&1; echo "fixture rc=$?"; tail -3 $O/fixture.log
  git diff -- crates/engine/tests/fixtures/integration_cards > $O/fixture.patch; git diff --stat -- crates/engine/tests/fixtures/integration_cards | tail -1
fi
echo "=== WS (with the regenerated fixtures)"; nice -n 15 cargo test -j 2 --workspace --no-fail-fast -- --test-threads 4 --skip game_state_stack_budget > $O/ws.log 2>&1; r=$?; echo "ws rc=$r"; [ $r -ne 0 ] && rc=$r
grep -E "^test .*FAILED|^test result: FAILED|^error|overflowed" $O/ws.log | cut -c1-250 | head -80
echo "passed $(grep -oE '[0-9]+ passed' $O/ws.log | awk '{s+=$1}END{print s}')"
echo "DONE rc=$rc"; exit $rc
