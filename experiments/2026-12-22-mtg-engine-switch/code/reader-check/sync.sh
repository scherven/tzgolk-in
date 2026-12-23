#!/bin/bash
# The tree to the repo's HEAD, my edits to four test files carried over.
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; T=$W/tree/mtg/aky/tests; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
old=$(cat $W/base.txt); L="walk/both.rs games.rs reader.rs boards.rs positions.json"; rm -rf $F/m; mkdir -p $F/m/mine/walk $F/m/base/walk
for p in $L; do cp $T/$p $F/m/mine/$p; git show $old:mtg/aky/tests/$p > $F/m/base/$p; done
bash $W/head.sh tree
for p in $L; do git merge-file $T/$p $F/m/base/$p $F/m/mine/$p; echo "$p $?"; done; git diff --no-index --stat $F/m/base $T 2>/dev/null | grep -c zz; cat $W/base.txt
