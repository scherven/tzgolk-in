#!/bin/bash
# The rules tester's positions played on in both engines, in chunks of 1,500.
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; . $W/env.sh
for from in 0 1500 3000 4500 6000 7500; do
  [ -s $F/gen-$from.txt ] && continue
  FILE=$W/genp.jsonl FROM=$from GAMES=1500 $W/games --include-ignored --nocapture > $F/gen-$from.tmp 2>&1; echo "gen $from exit $?"
  mv $F/gen-$from.tmp $F/gen-$from.txt
done
