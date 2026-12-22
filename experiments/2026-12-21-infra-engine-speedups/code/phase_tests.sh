#!/bin/bash
# phase's own unit tests of the modules that tzgolk/perf touches, on NEW (tzgolk/perf, merged with 14c2535128) and OLD (14c2535128 with the keyword-order fix, in lean-src), one test binary at a time.
# Results: tests/{new,old}-{lib,ai}.txt; a result that is there is not made again. guard.py's limits: ends itself at 11 GB swap or under 12% free memory.
E=$(cd "$(dirname "$0")" && pwd); W=$(cd "$E/../../../../phase-wt.nosync" && pwd); T=$E/tests; mkdir -p $T; export CARGO_TARGET_DIR=$E/target-tests.nosync CARGO_BUILD_JOBS=4
MODS="game::casting game::costs game::deck_loading game::derived game::effects::choose game::effects::token game::engine game::filter game::game_object game::layers game::mana_sources game::off_zone_characteristics game::public_state game::replacement game::triggers game::visibility game::zones ai_support types::game_state types::object_map types::shared_rows"
set -m  # each job gets its own process group, so that a stop reaches the compiler too
P=; trap '[ -n "$P" ] && kill -TERM -- -$P; exit 130' TERM INT
rc=0
one() { # NAME DIR ARGS...
  local n=$1 d=$2; shift 2; [ -e $T/$n.txt ] && { echo "$n: there already"; return; }
  (cd $d && exec nice -n 15 cargo test -j 4 "$@") > $T/$n.part 2>&1 & local p=$!; P=$p
  while kill -0 $p 2>/dev/null; do
    sw=$(sysctl -n vm.swapusage | sed -E 's/.*used = ([0-9.]+)M.*/\1/' | cut -d. -f1); fr=$(memory_pressure -Q | grep -oE '[0-9]+%' | tail -1 | tr -d %)
    if [ "$sw" -gt 11264 ] || [ "$fr" -lt 12 ]; then echo "$n: stopped for memory (swap ${sw} MB, free ${fr}%)"; kill -TERM -- -$p; wait $p 2>/dev/null; rc=9; return; fi
    sleep 5
  done
  wait $p; local r=$?; P=; mv $T/$n.part $T/$n.txt; echo "$n: exit code $r; $(grep -E '^test result' $T/$n.txt | tail -1)"; grep -E '^test .*FAILED|^error' $T/$n.txt | head -30
  [ $r -ne 0 ] && rc=1
}
one new-lib $W/perf -p phase-engine --lib -- --test-threads 6 $MODS
one old-lib $W/lean-src -p phase-engine --lib -- --test-threads 6 $MODS
one new-i4 $W/perf -p phase-engine --test integration_4 -- --test-threads 6 draft_cards
one old-i4 $W/lean-src -p phase-engine --test integration_4 -- --test-threads 6 draft_cards
one new-ai $W/perf -p phase-ai --lib -- --test-threads 6 sacrifice_cost_mana_gate manland
one old-ai $W/lean-src -p phase-ai --lib -- --test-threads 6 sacrifice_cost_mana_gate manland
echo "== tests that end differently"
for k in lib i4 ai; do for v in new old; do grep -E '^test .* \.\.\. (ok|FAILED|ignored)' $T/$v-$k.txt | sed 's/ - should panic//' | sort > $T/$v-$k.lines; done; echo "$k: only in or different in NEW (<) / OLD (>)"; diff $T/new-$k.lines $T/old-$k.lines | grep '^[<>]' | head -40; done
exit $rc
