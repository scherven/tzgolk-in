#!/bin/bash
# queue the object-list dump for my two self-play sets
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in || exit 1
Q="python3.12 mtg/tools/lab_queue.py --lane cpu"
E="--env MTG_FORMAT=set:FDN --env MTG_HUMAN_DECKS={repo}/mtg/data.nosync/runs/bridge/decks/current.jsonl --env MTG_CHECK_TARGETS=1"
$Q --prio 45 --add netstudy-hold-4-extras $E -- bash -c 'for d in mtg/data.nosync/lab/net-study/hold-c08/c*/; do mtg/data.nosync/lab/bin/mtg-play8 extras --dir "$d" --threads {threads} || exit 1; done'
$Q --prio 50 --add netstudy-roll-5-extras $E -- bash -c 'for d in mtg/data.nosync/lab/net-study/roll-c08/c*/; do mtg/data.nosync/lab/bin/mtg-play8 extras --dir "$d" --threads {threads} || exit 1; done'
