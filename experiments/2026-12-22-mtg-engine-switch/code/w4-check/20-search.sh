. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
export MTG_HUMAN_DECKS=$W/decks.jsonl
set -x
time $A collect --net $N4 --search sims=8,k=4,turns=2,play=net,frac=0.3,all=1 --games 8 --seed 9 --threads 1 --lanes 8 --out $O/s-a
time $A collect --net $N4 --search sims=8,k=4,turns=2,play=net,frac=0.3,all=1 --games 8 --seed 9 --threads 1 --lanes 2 --out $O/s-b
for d in s-a s-b; do $A replay-check --log $O/$d/games-00.bin.zst; $A stats --log $O/$d/games-00.bin.zst > $O/$d/stats.jsonl; cat $O/$d/done; echo; cat $O/$d/notes.jsonl; done
time $A arena --a search:$N4@sims=8,k=4,turns=3,same=1 --b net:$N4 --deals 4 --threads 1 --lanes 8 --seed 3 --quiet --results $O/ar1.jsonl --log $O/ar1.bin.zst
time $A arena --a search:$N4@sims=8,k=4,turns=3,same=1 --b net:$N4 --deals 4 --threads 1 --lanes 1 --seed 3 --quiet --results $O/ar2.jsonl --log $O/ar2.bin.zst
time $A arena --a search:$N1@sims=8,k=4,end=1,all=1 --b bot:floor_random --deals 2 --threads 1 --lanes 4 --seed 4 --quiet --results $O/ar3.jsonl --log $O/ar3.bin.zst
sort $O/ar1.jsonl | md5; sort $O/ar2.jsonl | md5
for d in 1 3; do $A replay-check --log $O/ar$d.bin.zst; done
rm -f $O/bank.jsonl
time $A bank --net $N4 --out $O/bank.jsonl --games 2 --rates 0.05,0.05 --worlds 8 --k 3 --threads 1 --seed 2
wc $O/bank.jsonl
