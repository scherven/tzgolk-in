#!/bin/bash
# recovered verbatim from wingspan/data.nosync/experiments/c4a-diag/diag.sh (diag driver); never committed; copied by the 2026-12-21 Wingspan backfill
# Noise floor, Q error, policy sharpness and value accuracy on c4a gen 4's own
# self-play games (src/bin/diag.rs). Resumable.
cd "$(dirname "$0")/../../.."
D=data/experiments/c4a-diag
$D/diag --spec "$(cat $D/spec.txt)" --games 120 --p 0.04 --reps 4 --k 8 --threads 6 --out $D/diag.jsonl >> $D/diag.log 2>&1 && echo done >> $D/diag.log
