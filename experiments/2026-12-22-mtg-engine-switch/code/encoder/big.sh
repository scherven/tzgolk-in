#!/bin/bash
# The two large runs: without and with the combat inputs.
W=/private/tmp/claude-501/s/891920145250/scratchpad/w2
$W/enc.sh $W/aky-1 check encoder --games 2000 > $W/big-off.json 2> $W/big-off.err; echo "exit $?" >> $W/big-off.json
MTG_COMBAT_OBS=1 $W/enc.sh $W/aky-1 check encoder --games 2000 --seed 2000 > $W/big-on.json 2> $W/big-on.err; echo "exit $?" >> $W/big-on.json
