#!/bin/bash
# land.sh MSGFILE: what I changed in the tree since base.txt, into the repo and one commit; others' edits stay as they are.
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; F=$W/../fin; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
base=$(cat $W/base.txt); rm -rf $F/a $F/b; mkdir -p $F/a/mtg/aky $F/b/mtg/aky
git archive $base mtg/aky | tar -x -C $F/a
rsync -a --exclude 'target*' --exclude golden --exclude planted $W/tree/mtg/aky/ $F/b/mtg/aky/
(cd $F && diff -ruN a/mtg b/mtg > my.patch); grep "^+++" $F/my.patch
git diff --cached --quiet || { echo "something is staged"; exit 1; }
git apply --check --cached $F/my.patch && git apply --check $F/my.patch || exit 1
git apply --cached $F/my.patch && git apply $F/my.patch && git commit -q -F $1 && git log --oneline -1 && git show --stat HEAD | tail -12
