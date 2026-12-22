#!/bin/bash
# Build the scratch mtg-play (iter profile) against the engine worktree; stopped if a process passes LIMIT GB.
# usage: build.sh NAME     the binary is copied to perfws/bin/NAME
W=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/perfws
S=/private/tmp/claude-501/s/742755005323/scratchpad/engine
cd $W/mtg || exit 1
python3.12 $S/guard.py ${LIMIT:-10} $S/guard.log -- nice -n 10 cargo build -j ${JOBS:-4} --profile iter --bin mtg-play || exit 1
mkdir -p $W/bin && cp target.nosync/iter/mtg-play $W/bin/$1 && ls -la $W/bin/$1
