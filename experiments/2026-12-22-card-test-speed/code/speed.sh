#!/bin/bash
# speed.sh OUT: rebuild and run times of the full card test, plain against optimized libraries. For the night queue.
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; HERE="$(cd "$(dirname "$0")" && pwd)"; OUT="$1"; mkdir -p "$OUT"
cd $R/mtg/phase-wt.nosync/ori-build || exit 1
export CARGO_TARGET_DIR=$R/mtg/target.nosync CARGO_PROFILE_DEV_DEBUG=none CARGO_PROFILE_TOOL_DEBUG=none RUSTFLAGS=
unset MTG_PHASE RUSTC_WORKSPACE_WRAPPER
git checkout -q -f --detach 56d4353277 || exit 1
trap 'git checkout -q -f HEAD' EXIT
t() { local n="$1" a=$(date +%s); shift; "$@" > "$OUT/$n.log" 2>&1; local r=$?; echo "$n $(( $(date +%s) - a ))s rc=$r swap=$(sysctl -n vm.swapusage | sed 's/.*used = \([^ ]*\).*/\1/')" | tee -a "$OUT/times.txt"; }
# A card fix usually touches the parser and the engine, so everything above them is built again.
edit() { git checkout -q -f HEAD; echo "pub fn speed_probe_$1() -> u32 { $1 }" >> crates/phase-parser/src/lib.rs; echo "pub fn speed_probe_$1() -> u32 { $1 }" >> crates/engine/src/lib.rs; }
build() { nice -n 15 cargo test -j "$1" --workspace --no-run; }
run() { nice -n 15 cargo test -j 4 --workspace --no-fail-fast -- --test-threads "$1" --skip game_state_stack_budget; }
edit 1; t plain-rebuild-j4 build 4
edit 2; t plain-rebuild-j8 build 8
t plain-run-8threads run 8
export RUSTC_WORKSPACE_WRAPPER="$HERE/rustc-opt.sh"
t opt-first-build-j8 build 8
edit 3; t opt-rebuild-j8 build 8
t opt-run-8threads run 8
export OPT_THREADS=4
t optz-first-build-j6 build 6
edit 4; t optz-rebuild-j6 build 6
exit 0
