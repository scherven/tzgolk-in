#!/bin/bash
# run2.sh: debug crit: 2,000 random games (det), walks with deals; then release mass runs
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3; cd $S; mkdir -p out
L="python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py 2"

D=$S/crit/target/dbg/crit
$L $D det rnd 2000 40000 2 > out/dbg-det-rnd.txt 2>&1
$L $D det fdn 500 30000 2 > out/dbg-det-fdn.txt 2>&1
$L $D walk rnd 400 34000 2 10 > out/dbg-walk-rnd.txt 2>&1
$L $D walk fdn 400 34000 2 10 > out/dbg-walk-fdn.txt 2>&1
echo done >> mkd.log
C=$S/crit/target/release/crit
$L $C walk fdn 3000 50000 2 10 > out/walk-fdn.txt 2>&1
$L $C walk rnd 1500 60000 2 10 > out/walk-rnd.txt 2>&1
ROUGH=1 $L $C walk fdn 300 6300 2 40 > out/walk-fdn-rough.txt 2>&1
$L $C boards 3000 400000 2 5 > out/boards-5.txt 2>&1
$L $C boards 1500 200000 2 16 > out/boards-16.txt 2>&1
$L $C pay 600000 500000 2 fdn > out/pay-fdn.txt 2>&1
$L $C pay 600000 0 2 all > out/pay-all.txt 2>&1
$L $C start 4000 > out/start.txt 2>&1
$L $C leak 5000 > out/leak.txt 2>&1
echo alldone >> mkd.log
