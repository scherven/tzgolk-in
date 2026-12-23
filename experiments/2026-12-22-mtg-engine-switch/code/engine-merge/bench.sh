#!/bin/bash
# bench.sh: aky-time with the layer now (new) and the rules branch alone (rules), then instructions of all four
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3
L="python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py"
for v in ${V:-new rules}; do
  F=""; [ $v = new ] && F="--features layer"
  (cd $S/bench/$v && CARGO_TARGET_DIR=$S/bench/target-$v $L 2 cargo build --release --bin aky-time $F) > $S/bench/build-$v.log 2>&1 || exit 1
  cp $S/bench/target-$v/release/aky-time $S/bench/aky-time-$v
done
for b in base 6; do cp -n $S/../engine2/bin/aky-time-$b $S/bench/; done
rm -f $S/bench/instr.txt
for w in "games random random 1000 1 5" "games greedy greedy 150 1 5" "look 150 5"; do for b in base 6 rules new; do
  $L 1 /usr/bin/time -l $S/bench/aky-time-$b $S/../engine2/d200.jsonl $w > $S/bench/instr.tmp 2>&1
  n=$(awk '/instructions retired/{print $1/1e9}' $S/bench/instr.tmp)
  echo "$b | $w | $n | $(grep -v "^ " $S/bench/instr.tmp | head -4 | tr '\n' ' ')" >> $S/bench/instr.txt
done; done
