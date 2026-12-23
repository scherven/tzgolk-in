S=/private/tmp/claude-501/s/891920145250/scratchpad/together; . $S/env.sh; mkdir -p $S/r5
A=$S/aky4
NET=net:$PWD/data.nosync/runs/play-steps/nets/i00080.safetensors
count() { n=$1; shift; slots 1 /usr/bin/time -l $A arena "$@" --threads 1 --quiet --once > $S/r5/$n.out 2> $S/r5/$n.err; echo "$n $(grep instructions $S/r5/$n.err | awk '{print $1}')"; }
for b in random bot:heuristic bot:floor bot:floor_random; do t=$(echo $b | tr -d ':'); for n in 20 420; do count $t-$n --a $b --b $b --deals $n --seed 31; done; done
for m in 4 5; do for n in 10 60; do count net$m-$n --a "$NET^$m@1" --b "$NET^$m@1" --deals $n --seed 31; done; done
slots 3 $A arena --a "$NET^4@1" --b bot:floor --deals 500 --seed 6000000 --threads 3 --quiet --results $S/r5/net.jsonl --out $S/r5/net.json > $S/r5/net.log 2>&1; echo "net $?"
echo done
