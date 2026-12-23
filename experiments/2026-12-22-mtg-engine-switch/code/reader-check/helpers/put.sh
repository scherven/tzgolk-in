# My changed files (against base.txt) to the repo, if nobody has changed them since.
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; T=$W/tree/mtg/aky; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
base=$(cat $W/base.txt); mine=""
for f in $(cd $T && find src tests README.md -type f | grep -v golden); do
  git show $base:mtg/aky/$f 2>/dev/null | cmp -s - $T/$f || mine="$mine $f"
done
for f in $mine; do
  if [ -n "$(git diff --name-only $base -- mtg/aky/$f)" ]; then echo "CHANGED by somebody: $f"; exit 1; fi
done
for f in $mine; do cp $T/$f mtg/aky/$f; echo "mtg/aky/$f"; done > $W/put.txt; cat $W/put.txt
