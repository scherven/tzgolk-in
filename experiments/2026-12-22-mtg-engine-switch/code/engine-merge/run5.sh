#!/bin/bash
# run5.sh: once more on the last commit: all tests, 2,000 random debug games, random walks
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3; cd $S; mkdir -p out5
L="python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py 2"
./full.sh full-5.log
./mk.sh dbg > mk5.log 2>&1 || exit 1
$L $S/crit/target/dbg/crit det rnd 2000 80000 2 > out5/dbg-det-rnd.txt 2>&1
$L $S/crit/target/dbg/crit det fdn 500 80000 2 > out5/dbg-det-fdn.txt 2>&1
./mk.sh release >> mk5.log 2>&1 || exit 1
$L $S/crit/target/release/crit walk rnd 4000 70000 2 10 > out5/walk-rnd.txt 2>&1
echo alldone >> mk5.log
