W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; . $W/env.sh
time FROM=$1 GAMES=$2 $W/games --include-ignored --nocapture > $W/${3:-g1.log} 2>&1
