#!/bin/bash
. /private/tmp/claude-501/s/891920145250/scratchpad/w4fin/env.sh
$SL ${1:-1} cargo build --release -p mtg-aky --bin aky-play 2>&1 | tail -30
[ ${PIPESTATUS[0]} = 0 ] && cp target.nosync/release/aky-play $W/p.new && mv $W/p.new $W/aky-play && echo BUILT
