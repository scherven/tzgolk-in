#!/bin/bash
# Type-check the scratch workspace against the engine worktree, one job, no incremental files, stopped at LIMIT GB.
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/perfws/mtg
export CARGO_INCREMENTAL=0
exec python3.12 /private/tmp/claude-501/s/742755005323/scratchpad/engine/guard.py ${LIMIT:-5.5} /private/tmp/claude-501/s/742755005323/scratchpad/engine/guard.log -- cargo check -j ${JOBS:-2} -p mtg-ai
