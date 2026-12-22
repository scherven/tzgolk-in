#!/bin/bash
# Pause (SIGSTOP) my arena PID while the night job runs a timing step; resume after.
PID=$1; ST=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/night/status.json
paused=0
while kill -0 $PID 2>/dev/null; do
  note=$(python3 -c "import json,sys;print(json.load(open(sys.argv[1])).get('note',''))" $ST 2>/dev/null)
  case "$note" in
    compile-speed-302|compile-speed-309|engine-timing)
      [ $paused = 0 ] && { kill -STOP $PID; paused=1; echo "$(date +%T) paused ($note)"; } ;;
    *) [ $paused = 1 ] && { kill -CONT $PID; paused=0; echo "$(date +%T) resumed ($note)"; } ;;
  esac
  sleep 20
done
echo "$(date +%T) arena $PID gone"
