#!/bin/bash
# run3.sh: rebuilt release crit, more random walks, large boards again, all tests, instruction counts
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3; cd $S; mkdir -p out3
L="python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py 2"
./mk.sh release > mk.log 2>&1 || exit 1
C=$S/crit/target/release/crit
$L $C boards 1500 200000 2 16 > out3/boards-16.txt 2>&1
$L $C walk rnd 4000 70000 2 10 > out3/walk-rnd.txt 2>&1
echo walks >> mk.log
./full.sh full-3.log
./bench.sh
echo alldone >> mk.log
