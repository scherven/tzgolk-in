#!/bin/bash
# cg.sh DIR cargo-args...: N (default 1) slots
D=$1; shift
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3
export CARGO_TARGET_DIR=${CTD:-$S/target-dev}
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
export RUST_MIN_STACK=16777216
cd "$D" && time python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py ${N:-1} cargo "$@"
