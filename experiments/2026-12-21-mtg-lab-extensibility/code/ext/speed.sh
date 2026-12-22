#!/bin/bash
# Copied verbatim from /private/tmp/claude-501/s/742755005323/scratchpad/ext/speed.sh on 2026-12-21 (uncommitted when copied) for the experiment record; the body below is unchanged.
# The same 1,200 FDN games: the plain binary, the stand-in with one set, with three "sets" (all FDN). Twice, alternating.
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
C08=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors
for r in 1 2; do
 for k in plain f1 f4; do
  out=/private/tmp/claude-501/s/742755005323/scratchpad/ext/speed-$k-$r; [ -e $out.txt ] && continue
  t0=$(python3.12 -c 'import time;print(time.time())')
  if [ $k = plain ]; then MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=/private/tmp/claude-501/s/742755005323/scratchpad/ext/decks/heur-FDN.jsonl /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/heur-lab/bin/mtg-play7 collect --net $C08 --out $out --games 1200 --players 2 --threads $1 --seed 9 --quiet > /dev/null
  else MULTI_CONFIG=/private/tmp/claude-501/s/742755005323/scratchpad/ext/multi-$k.json python3.12 mtg/tools/multi_set.py collect --net $C08 --out $out --games 1200 --players 2 --threads $1 --seed 9 --quiet > /dev/null; fi
  python3.12 -c "import time,json;d=json.load(open('$out/done'));s=time.time()-$t0;print('$k run $r:',round(s,1),'s,',d['games'],'games,',d['records'],'decisions,',round(d['records']/s,1),'decisions/s')" | tee $out.txt
  rm -rf $out
 done
done
