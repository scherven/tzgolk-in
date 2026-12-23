# cmp.sh NEW: same games as aky4, and instructions per game
S=/private/tmp/claude-501/s/891920145250/scratchpad/together; . $S/env.sh; mkdir -p $S/cmp
cp target.nosync/release/aky-play $S/$1
for a in aky4 $1; do for b in random bot:heuristic bot:floor bot:floor_random; do t=$(echo $b | tr -d ':'); f=$S/cmp/$a-$t
  [ -f $f.done ] && [ $a = aky4 ] && continue
  slots 1 $S/$a check sound --games 2000 --seed 5300000 --pairs $b/$b --threads 1 2>/dev/null | grep -o '"hash":"[0-9a-f]*"' > $f.hash
  for n in 20 420; do slots 1 /usr/bin/time -l $S/$a arena --a $b --b $b --deals $n --seed 31 --threads 1 --quiet --once 2>&1 >/dev/null | grep "instructions" | awk '{print $1}' > $f.$n; done; touch $f.done
done; done
for b in random botheuristic botfloor botfloor_random; do for a in aky4 $1; do f=$S/cmp/$a-$b; echo "$b $a $(cat $f.hash) $(python3 -c "print(round(($(cat $f.420)-$(cat $f.20))/400e6,1),'M a game')")"; done; done
