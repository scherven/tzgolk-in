#!/bin/bash
# All tests of phase-engine and phase-ai on NEW (tzgolk/perf), one test binary at a time. Known to fail on the base too (the card-fix session's full run
# of 14c2535128): the two tactical_gate X-cost tests; game_state_stack_budget overflows its stack there and is left out. Result: tests/new-full.txt
E=$(cd "$(dirname "$0")" && pwd); W=$(cd "$E/../../../../phase-wt.nosync" && pwd); T=$E/tests; export CARGO_TARGET_DIR=$E/target-tests.nosync CARGO_BUILD_JOBS=4
set -m; P=; trap '[ -n "$P" ] && kill -TERM -- -$P; exit 130' TERM INT
cd $W/perf || exit 2; git log --oneline -1 | cat
nice -n 15 cargo test -j 4 -p phase-engine -p phase-ai --no-fail-fast -- --test-threads 6 --skip game_state_stack_budget > $T/new-full.part 2>&1 & P=$!
while kill -0 $P 2>/dev/null; do
  sw=$(sysctl -n vm.swapusage | sed -E 's/.*used = ([0-9.]+)M.*/\1/' | cut -d. -f1); fr=$(memory_pressure -Q | grep -oE '[0-9]+%' | tail -1 | tr -d %)
  if [ "$sw" -gt 11264 ] || [ "$fr" -lt 12 ]; then echo "stopped for memory (swap $sw MB, free $fr%)"; kill -TERM -- -$P; exit 9; fi
  sleep 5
done
wait $P; r=$?; mv $T/new-full.part $T/new-full.txt; echo "exit code $r"; grep -E '^test result|^error' $T/new-full.txt | sort | uniq -c | head -40; grep -E '^test .*FAILED' $T/new-full.txt; exit $r
