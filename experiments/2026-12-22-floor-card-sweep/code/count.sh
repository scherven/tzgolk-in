#!/bin/bash
# count.sh PROGRAM OUT: overrules per game, nothing played out
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync
export MTG_FORMAT=set:FDN MTG_DECK_MODEL=$R/human/fdn-deck-model.json MTG_HUMAN_DECKS=$R/runs/floor-overrules/decks.jsonl MTG_MAX_GAME_SECS=120
rm -f $2; $1 overrule --net $R/runs/play-steps/nets/i00080.safetensors --combat 1 --out $2 --games 100 --worlds 0 --threads 6 --seed 1 >/dev/null 2>$2.err
python3 -c "
import json,sys
from collections import Counter
c=Counter();n=0
for l in open('$2'):
    r=json.loads(l)
    if r.get('done'): n+=1; c.update(r['overruled'])
print(n,'games',round(sum(c.values())/n,2),{k:round(v/n,2) for k,v in c.most_common()})"
