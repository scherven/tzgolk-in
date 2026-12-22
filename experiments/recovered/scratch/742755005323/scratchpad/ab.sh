#!/bin/bash
# usage: ab.sh LABEL=BIN [LABEL=BIN ...]   same 40 arena deals through each binary, side by side; instructions and cycles
R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; S=/private/tmp/claude-501/s/742755005323/scratchpad
export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$R/mtg/data.nosync/runs/bridge/decks/current.jsonl
for x in "$@"; do
  l=${x%%=*}; b=${x#*=}
  /usr/bin/time -l $b arena --a net:$R/mtg/data.nosync/lab/nets/avg-1060-1960.safetensors --b net:$R/mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors --deals ${DEALS:-40} --players 2 --threads ${THREADS:-2} --seed 4711 --quiet > $S/ab-$l.json 2> $S/ab-$l.txt &
done
wait
for x in "$@"; do
  l=${x%%=*}
  echo "$l $(grep instructions $S/ab-$l.txt | awk '{printf "%.1fG instr ", $1/1e9}')$(grep 'cycles elapsed' $S/ab-$l.txt | awk '{printf "%.1fG cycles ", $1/1e9}')$(grep real $S/ab-$l.txt | awk '{printf "%.1fs wall %.1fs cpu ", $1, $3+$5}')$(grep 'maximum resident' $S/ab-$l.txt | awk '{printf "%.0f MB ", $1/1e6}')$(cut -d, -f5-8 $S/ab-$l.json | cut -c1-90)"
done
