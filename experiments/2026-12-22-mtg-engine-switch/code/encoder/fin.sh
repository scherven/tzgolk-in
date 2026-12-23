#!/bin/bash
# The two large runs: without and with the combat inputs.
W=/private/tmp/claude-501/s/891920145250/scratchpad/w2
$W/enc.sh $W/aky-4 check encoder --games 2000 --seed 10000 > $W/fin-off.json 2> $W/fin-off.err; echo "exit $?" >> $W/fin-off.json
MTG_COMBAT_OBS=1 $W/enc.sh $W/aky-4 check encoder --games 2000 --seed 12000 > $W/fin-on.json 2> $W/fin-on.err; echo "exit $?" >> $W/fin-on.json
