cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build/crates/engine
export RUST_MIN_STACK=16777216 CARGO_MANIFEST_DIR=$PWD; T=$1
O="-Z unstable-options --report-time"
nice -n 15 $T/main $O --test-threads 3 mandatory_loop_draws > $T/loop.log 2>&1 &
nice -n 15 $T/main $O --test-threads 3 --skip mandatory_loop_draws > $T/rest.log 2>&1 &
wait
