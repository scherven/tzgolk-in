. /private/tmp/claude-501/s/891920145250/scratchpad/w3check/env.sh
build deeds || exit 1
run() { env FROM=$1 GAMES=$2 DECKS=$3 MTG_FORMAT=set:$4 $5 $W/deeds options --nocapture > $W/runs/big-$4-$3$6.txt 2>&1; }
for d in human two any; do run 100000 6000 $d FDN A=1; done
for d in two any; do run 200000 5000 $d DSK A=1; done
for d in human two any; do run 300000 1500 $d FDN BOARDS=1 -boards; done
run 300000 1500 any DSK BOARDS=1 -boards
run 400000 1000 pool FDN A=1
