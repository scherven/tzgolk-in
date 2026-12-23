#!/bin/bash
C=${1:-/private/tmp/claude-501/s/891920145250/scratchpad/eng3/crit/target/release/crit}
r() { echo "### $*"; "$@" 2>&1 | cut -c1-700 | tail -25; }
r $C pay 1 500403 1 fdn
r $C walk fdn 60 0 3 10
ROUGH=1 r $C walk fdn 1 6496 1 40
r $C walk fdn 1 165 1 10
r $C boards 1 406361 1 5
r $C walk rnd 1 1151 1 10
TELL= r $C det rnd 1 248 1 | grep -v " step "
r $C boards 1 200022 1 16
r $C boards 1 202639 1 16
r $C boards 1 204031 1 16
r $C pay 30000 0 3 all
