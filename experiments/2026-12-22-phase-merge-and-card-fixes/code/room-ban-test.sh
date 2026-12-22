#!/bin/bash
# Test of the ban rule for two-part cards, in the play check's workspace (warm build).
kill $SSH_AGENT_PID 2>/dev/null
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; cd $R/mtg/data.nosync/ori-check/room-ws/mtg || exit 1
cp $R/mtg/room/src/cards.rs room/src/cards.rs
export CARGO_PROFILE_ITER_DEBUG=none CARGO_PROFILE_ITER_CODEGEN_UNITS=32 RUSTFLAGS="-Zthreads=8 -Zshare-generics=y"
nice -n 15 cargo test --profile iter -p mtg-room --lib -j 8 --target-dir ../target -- --test-threads 4 cards::; rc=$?
nice -n 15 cargo build --profile iter --bin room -j 8 --target-dir ../target || rc=$?
for s in ORI DSK; do ../target/iter/room format --format set:$s; done
echo "DONE rc=$rc"; exit $rc
