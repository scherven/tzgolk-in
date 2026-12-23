#!/bin/bash
# last.sh: tests, then the checks of big.sh with the program built from the final code
export DECKS=/private/tmp/claude-501/s/891920145250/scratchpad/w4game/decks-clean.jsonl
. /private/tmp/claude-501/s/891920145250/scratchpad/w4fin/env.sh
$W/tests.sh > $W/tests-last.txt 2>&1
grep -q "error\|FAILED" $W/tests-last.txt && { echo TESTS-BAD; exit 1; }
$W/build.sh 1 > $W/build.log 2>&1; grep -q BUILT $W/build.log || { echo BUILD-BAD; exit 1; }
cp $W/aky-play $W/aky-play-big; (cd $R; git log --oneline -1; git status --short mtg/aky) > $W/last-from.txt
rm -rf $W/big3; $W/big.sh big3
echo LAST-DONE
