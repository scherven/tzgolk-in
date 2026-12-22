#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/birdvalue-bmb/run.sh (launcher for bmboucher's net self-play bird log); never committed; copied by the 2026-12-21 Wingspan backfill
# bmboucher's net, greedy, self-play in their engine, 2 players: bird log for
# tools/bird_value.py. 6 processes, 100k games; resumable (rerun). Stop: pkill -INT -f native_birdlog
cd "$(dirname "$0")/../../.."
for k in 0 1 2 3 4 5; do
  /Users/simonchervenak/Documents/GitHub/ext.nosync/bmboucher-wingspan/.venv/bin/python -I tools/xbridge/native_birdlog.py --games 100000 --players 2 --shard $k --shards 6 --ids data/experiments/birdvalue-bmb/ids.json --out data/experiments/birdvalue-bmb/games-$k.jsonl 2>> data/experiments/birdvalue-bmb/log.txt &
done
wait
echo done >> data/experiments/birdvalue-bmb/log.txt
