# cmp.sh PROGRAM : time of level 1 and 2, and differences of 2 against 1 and against the whole look-ahead
S=/private/tmp/claude-501/s/891920145250/scratchpad; P=$1
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$PWD/mtg/data.nosync/human/fdn-deck-model.json MTG_HUMAN_DECKS=$PWD/mtg/data.nosync/runs/floor-overrules-2/decks.jsonl
N=$PWD/mtg/data.nosync/runs/play-steps/nets/i00080.safetensors
A="arena --a net:$N^4@1 --b net:$N^4@1 --quiet"
t() { /usr/bin/time -p env MTG_FLOOR_QUICK=$1 MTG_FLOOR_PROF=1000 $P $A --deals 40 --threads 1 --seed 3 > $S/t$1.txt 2>&1; echo "level $1: $(grep -E '^user' $S/t$1.txt)"; }
t 1 & t 2 &
MTG_FLOOR_QUICK=2 MTG_FLOOR_COMPARE=2 MTG_FLOOR_AGAINST=1 timeout 70 $P $A --deals 60 --threads 3 --seed 21 > $S/c21.txt 2>&1 &
MTG_FLOOR_QUICK=2 MTG_FLOOR_COMPARE=2 timeout 70 $P $A --deals 60 --threads 3 --seed 22 > $S/c20.txt 2>&1 &
wait
for f in c21 c20; do echo "$f: $(grep FLOORCOMPARE $S/$f.txt | tail -1)"; echo "  struck/forced differ: $(grep FLOORDIFF $S/$f.txt | python3 -c "
import sys,re
n=0;w=0
for l in sys.stdin:
    if 'no world' in l: w+=1
    k=re.findall(r'(forced: .*?), struck: (\[.*?\]), leans',l)
    if len(k)==2 and k[0]!=k[1]: n+=1
print(n,'world',w)")"; done
grep -A1 FLOORPROF $S/t2.txt | tail -2 | cut -c1-900 | tr '|' '\n'
