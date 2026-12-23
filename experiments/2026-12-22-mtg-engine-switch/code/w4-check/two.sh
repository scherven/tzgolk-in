. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
export MTG_HUMAN_DECKS=$W/decks.jsonl
$A check sound --games 200 --seed 1 --threads 2
$A collect --net $N4 --past $N1 --past-prob 0.3 --games 60 --seed 5 --threads 2 --lanes 7 --out $O/c-2
$A collect --net $N4 --search sims=8,k=4,turns=2,play=net,frac=0.3,all=1 --games 8 --seed 9 --threads 2 --lanes 3 --out $O/s-2
