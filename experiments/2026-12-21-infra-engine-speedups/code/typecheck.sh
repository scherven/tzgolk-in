#!/bin/bash
# usage: typecheck.sh NAME DIR CARGO-ARGS...
# Waits until no cargo or rustc has run for a minute and swap is at 8 GB or less, then runs `cargo check` in DIR
# with 2 jobs, under the 7 GB watchdog. Stops its own check when swap goes above 10 GB. Output: tc-NAME.log
S=/private/tmp/claude-501/s/742755005323/scratchpad/engine
W=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/perfws
name=$1; dir=$2; shift 2
swap() { sysctl -n vm.swapusage | sed -E 's/.*used = ([0-9]+)\..*/\1/'; }
ok=0
for i in $(seq 1 2800); do
  if ps -axo comm= | grep -qE '(^|/)(cargo|rustc)$'; then ok=0; else ok=$((ok + 1)); fi
  u=$(swap)
  [ $ok -ge 2 ] && [ "$u" -le 8192 ] && break
  sleep 5
done
[ $ok -ge 2 ] && [ "$u" -le 8192 ] || { echo "the machine did not get free, swap $u MB"; exit 3; }
echo "$(date '+%H:%M:%S') start, swap $u MB"
cd "$dir" || exit 4
CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never nice -n 10 python3.12 $S/guard.py 7 $S/ec/tc-$name.mem -- \
  cargo check --offline -j 2 --target-dir $W/mtg/target.nosync "$@" > $S/ec/tc-$name.log 2>&1 &
pid=$!; top=0
trap 'kill -TERM $pid 2>/dev/null' TERM INT
while kill -0 $pid 2>/dev/null; do
  u=$(swap); [ "$u" -gt $top ] && top=$u
  [ "$u" -gt 10240 ] && { echo "swap $u MB: stopping my check"; kill -TERM $pid; break; }
  sleep 3
done
wait $pid; rc=$?
echo "$(date '+%H:%M:%S') end, exit code $rc, highest swap $top MB, errors: $(grep -cE '^error' $S/ec/tc-$name.log)"
tail -3 $S/ec/tc-$name.log
exit $rc
