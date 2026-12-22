#!/bin/bash
# Midnight Snack fix, on the sweep branch with the faster engine merged in: the new test must fail without the fix and pass with it; then the related targeting tests.
kill $SSH_AGENT_PID 2>/dev/null
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
cd $R/phase-wt.nosync/ori-build || exit 3
export CARGO_TARGET_DIR=$R/target.nosync CARGO_BUILD_JOBS=4 RUSTFLAGS=
C=f6a4f78466f7b124fda765ff97d6c6568ea18980; OLD=362b0e457d; F=crates/engine/src/game/targeting.rs; T=midnight_snack
git checkout -q --detach $C || exit 3
rc=0
echo "=== without the fix (must fail)"
git show $OLD:$F > $F || exit 3
nice -n 15 cargo test -j 4 -p phase-engine --test integration_3 -- --test-threads 4 $T 2>&1 | grep -E "^test |^test result|^error|panicked|left:|right:" | tee /tmp/snack-red.$$
grep -q "midnight_snack_is_not_offered_against_a_hexproof_opponent ... FAILED" /tmp/snack-red.$$ || { echo "NOT RED"; rc=5; }
rm -f /tmp/snack-red.$$
git checkout -q $C -- $F
run() { echo "=== $1"; shift; nice -n 15 cargo test -j 4 -p phase-engine "$@" > $0.out 2>&1; r=$?; grep -E "FAILED|^test result|^error|panicked" $0.out | head -40; echo "rc=$r"; [ $r -ne 0 ] && rc=$r; }
run "draft cards, hexproof, shroud, protection, targets: all integration tests" --no-fail-fast --tests -- --test-threads 4 draft_cards hexproof shroud protection target --skip game_state_stack_budget
rm -f $0.out
git status --short | head -5
echo "DONE rc=$rc"; exit $rc
