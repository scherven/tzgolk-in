#!/bin/bash
# cg.sh DIR cargo-args...: my cargo jobs, 4 threads for building, 3 for tests
D=$1; shift
S=/private/tmp/claude-501/s/891920145250/scratchpad/engine2
export CARGO_TARGET_DIR=${CTD:-$S/target-dev}
export RUST_TEST_THREADS=3 RAYON_NUM_THREADS=3 RUST_MIN_STACK=16777216 CARGO_BUILD_JOBS=4
cd "$D" && time cargo "$@"
