#!/bin/bash
# Keep a training run alive: (re)start tools/train_forever.py whenever it is not
# running, unless data/runs/RUN/STOP or data/runs/RUN/NO-WATCHDOG exists.
#
#   nohup tools/watchdog.sh all4 > data/runs/all4/watchdog.log 2>&1 &
#
# To stop everything for good:  touch data/runs/all4/NO-WATCHDOG
#                               touch data/runs/all4/STOP   (supervisor stops between generations)
# train_forever resumes from disk, so a restart never loses finished work.
set -u
RUN="${1:-all4}"
cd "$(dirname "$0")/.."
DIR="data/runs/$RUN"
PIDFILE="$DIR/supervisor.pid"
while true; do
  if [ -e "$DIR/NO-WATCHDOG" ]; then
    echo "$(date '+%F %T') NO-WATCHDOG present; watchdog exiting"
    exit 0
  fi
  if [ -e "$PIDFILE" ] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
    :
  elif [ -e "$DIR/STOP" ]; then
    : # stopped on purpose; wait for the STOP file to be removed
  else
    echo "$(date '+%F %T') supervisor not running; starting it"
    nohup python3 tools/train_forever.py --run "$RUN" >> "$DIR/supervisor.out" 2>&1 &
    echo $! > "$PIDFILE"
  fi
  sleep 120
done
