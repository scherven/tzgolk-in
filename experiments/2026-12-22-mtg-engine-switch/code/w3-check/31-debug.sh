. /private/tmp/claude-501/s/891920145250/scratchpad/w3check/env.sh
for i in 1 2 3 4 5 6; do cargo test -p mtg-aky --test deeds --no-run > $W/build-debug.txt 2>&1 && break; tail -20 $W/build-debug.txt; sleep 60; done
cp "$(sed -nE 's/.*Executable.*\((.*)\)$/\1/p' $W/build-debug.txt)" $W/deeds-debug || exit 1
W2=$W/deeds-debug
FROM=500000 GAMES=1500 $W2 options --nocapture > $W/runs/debug-FDN.txt 2>&1
FROM=500000 GAMES=1000 DECKS=any MTG_FORMAT=set:DSK $W2 options --nocapture > $W/runs/debug-DSK.txt 2>&1
FROM=500000 GAMES=500 DECKS=pool $W2 options --nocapture > $W/runs/debug-pool.txt 2>&1
