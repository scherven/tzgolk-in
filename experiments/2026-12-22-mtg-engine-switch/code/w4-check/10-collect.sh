. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
set -x
$A decks $MTG_HUMAN_DECKS $W/decks.jsonl
export MTG_HUMAN_DECKS=$W/decks.jsonl
$A spec > $O/spec.json; $A entities $O/ent.f32
rm -rf $O/c-a $O/c-b $O/c-r $O/s-a $O/s-b
$A collect --net $N4 --past $N1 --past-prob 0.3 --games 60 --seed 5 --threads 1 --lanes 64 --out $O/c-a
$A collect --net $N4 --past $N1 --past-prob 0.3 --games 60 --seed 5 --threads 1 --lanes 3 --out $O/c-b
$A collect --net $N4 --opp random --opp-prob 0.7 --games 60 --seed 6 --threads 1 --out $O/c-r
for d in c-a c-b c-r; do $A replay-check --log $O/$d/games-00.bin.zst; $A stats --log $O/$d/games-00.bin.zst > $O/$d/stats.jsonl; cat $O/$d/done; echo; cat $O/$d/notes.jsonl; done
