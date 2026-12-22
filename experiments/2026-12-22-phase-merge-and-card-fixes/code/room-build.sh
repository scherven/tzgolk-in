#!/bin/bash
# Room program + card-vocabulary program against the phase fix branch, in a workspace of its own
# (ori-check/room-ws: copy of mtg/{ai,room} and selfplay at HEAD, phase paths set to the fix worktree).
kill $SSH_AGENT_PID 2>/dev/null
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/ori-check/room-ws/mtg || exit 1
echo "phase $(git -C phase.nosync rev-parse --short=12 HEAD)"; sysctl vm.swapusage
CARGO_PROFILE_ITER_DEBUG=none CARGO_PROFILE_ITER_CODEGEN_UNITS=32 CARGO_INCREMENTAL=0 RUSTFLAGS="-Zthreads=8 -Zshare-generics=y" \
  nice -n 15 cargo build --profile iter --bin room --bin mtg-17l -j 8 --target-dir ../target
rc=$?; echo "DONE rc=$rc"; sysctl vm.swapusage; ls -la ../target/iter/room ../target/iter/mtg-17l; exit $rc
