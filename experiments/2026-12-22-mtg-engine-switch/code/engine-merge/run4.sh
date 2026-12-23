#!/bin/bash
# run4.sh: the final engine: all tests, debug games, random walks, the lists of cards tried out, instruction counts
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3; cd $S; mkdir -p out4
L="python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py 2"
./full.sh full-4.log
./mk.sh dbg > mk4.log 2>&1 || exit 1
$L $S/crit/target/dbg/crit det rnd 2000 80000 2 > out4/dbg-det-rnd.txt 2>&1
$L $S/crit/target/dbg/crit det fdn 500 80000 2 > out4/dbg-det-fdn.txt 2>&1
./mk.sh release >> mk4.log 2>&1 || exit 1
C=$S/crit/target/release/crit
$L $C walk rnd 4000 70000 2 10 > out4/walk-rnd.txt 2>&1
$L $C walk fdn 1000 70000 2 10 > out4/walk-fdn.txt 2>&1
V=new ./bench.sh
echo alldone >> mk4.log
