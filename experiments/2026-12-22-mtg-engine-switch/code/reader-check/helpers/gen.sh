W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; . $W/env.sh
FILE=$W/$1 FROM=$2 GAMES=$3 $W/games --include-ignored --nocapture > $W/$4 2>&1
