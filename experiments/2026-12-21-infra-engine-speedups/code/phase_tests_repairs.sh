#!/bin/bash
# After the full run (tests/new-full.txt, 9da982dc5a): the 8 failures by name on the repaired tzgolk/perf, inside a rerun of the two test programs that
# hold them. The worktree's card-data.json is now the one of e149/cards-final. Results: tests/new-lib2.txt, tests/new-i2.txt
E=$(cd "$(dirname "$0")" && pwd); W=$(cd "$E/../../../../phase-wt.nosync" && pwd); T=$E/tests; export CARGO_TARGET_DIR=$E/target-tests.nosync CARGO_BUILD_JOBS=4
P=; trap '[ -n "$P" ] && kill -TERM $P; exit 130' TERM INT
cd $W/perf || exit 2; git log --oneline -1 | cat; git status --short; bad=0
one() { # name, cargo arguments
  local n=$1; shift; [ -s $T/$n.txt ] && { echo "$n: already done"; return; }
  nice -n 15 cargo test -j 4 "$@" -- --test-threads 6 > $T/$n.part 2>&1 & P=$!
  while kill -0 $P 2>/dev/null; do
    sw=$(sysctl -n vm.swapusage | sed -E 's/.*used = ([0-9.]+)M.*/\1/' | cut -d. -f1); fr=$(memory_pressure -Q | grep -oE '[0-9]+%' | tail -1 | tr -d %)
    if [ "$sw" -gt 11264 ] || [ "$fr" -lt 12 ]; then echo "stopped for memory (swap $sw MB, free $fr%)"; kill -TERM $P; exit 9; fi
    sleep 3
  done
  wait $P; r=$?; mv $T/$n.part $T/$n.txt; [ $r = 0 ] || bad=1; echo "$n: exit code $r; $(grep '^test result' $T/$n.txt)"; grep -E '^test .*FAILED|^error' $T/$n.txt
}
one new-lib2 -p phase-engine --lib
one new-i2 -p phase-engine --test integration_2
echo "== by name"
for t in canonical_name_is_a_fixed_point_on_every_printed_name confirmed_misparse_default_schemes_full_export confirmed_misparse_full_export_population_and_unlisted_invariance every_hand_written_debug_impl_is_classified the_census_walk_assigns_each_compared_field_its_mechanism a_mana_cost_reaches_the_dry_run_on_both_paths a_generic_only_board_does_not_pay_for_the_ordering_snapshot cr733_authority_matrix_covers_the_fresh_write_census compares_like_the_plain_list debug_output_matches_bare_im_map offer_side_auto_payment_phase_accounting_has_exact_clone_ownership; do
  cat $T/new-lib2.txt $T/new-i2.txt | grep -E "^test .*$t \.\.\." || { echo "NOT RUN: $t"; bad=1; }
done
exit $bad
