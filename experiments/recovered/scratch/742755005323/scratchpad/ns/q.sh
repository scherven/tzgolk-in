#!/bin/bash
# q.sh gpu PRIO STEPNAME BATCH [MINUTES] [smoke]  -> queue one training step; q.sh ls -> waiting steps of both lanes
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in || exit 1
L=mtg/data.nosync/lab/queue
if [ "$1" = ls ]; then
  for lane in gpu cpu; do
    echo "== $lane"
    for f in $L/$lane/*.json; do
      d=${f%.json}
      if [ ! -e "$d.done" ]; then
        if [ -e "$d.log" ]; then echo "RUNNING $(basename "$d")"; else echo "        $(basename "$d")"; fi
      fi
    done
  done
  exit 0
fi
S=""
if [ "$6" = smoke ]; then S="--env NET_STUDY_SMOKE=1"; fi
python3.12 mtg/tools/lab_queue.py --lane "$1" --prio "$2" --add "$3" $S -- "{py}" mtg/tools/net_study.py run --batch "mtg/data.nosync/lab/net-study/batches/$4.json" --minutes "${5:-13}"
