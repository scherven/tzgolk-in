#!/bin/bash
# RUSTC_WORKSPACE_WRAPPER for test builds: the workspace's libraries get light optimization, the test programs don't
# (they are large and run little code of their own). Debug assertions and overflow checks stay on: rustc drops them
# by itself once opt-level is above 0. OPT_THREADS: threads for the compiler's front end.
rustc="$1"; shift
name=""; lib=""; test=""; prev=""
for a in "$@"; do
  [ "$prev" = "--crate-name" ] && name="$a"
  [ "$prev" = "--crate-type" ] && case "$a" in *lib*) lib=1;; esac
  [ "$a" = "--test" ] && test=1
  prev="$a"
done
extra=()
if [ -z "$test" ]; then
  case "$name" in
    engine|phase_parser|phase_ast|phase_ai|state_codec) [ -n "$lib" ] && extra=(-C opt-level=1 -C debug-assertions=on -C overflow-checks=on);;
  esac
fi
[ "$name" = engine ] && [ -n "$OPT_THREADS" ] && extra+=("-Zthreads=$OPT_THREADS")
exec "$rustc" "$@" ${extra[@]+"${extra[@]}"}
