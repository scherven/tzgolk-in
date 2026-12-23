. /private/tmp/claude-501/s/891920145250/scratchpad/together/env.sh
slots 2 cargo build --release -p mtg-ai --bin mtg > $S/phb.log 2>&1; echo "exit $?" >> $S/phb.log
cp target.nosync/release/mtg $S/mtg-phase
for f in floor flash easy medium hard open; do
  slots 1 $S/mtg-phase puzzles --format set:FDN --file puzzles/$f.json --agents floor --runs 3 --out-dir $S/puz-phase/$f > $S/puz-phase-$f.log 2>&1; echo "$f $?"
done
