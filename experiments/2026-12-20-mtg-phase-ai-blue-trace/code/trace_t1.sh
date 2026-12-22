# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T04:07:04.213Z UTC).
# 6 traced all-phase rooms.
mkdir -p data.nosync/blue-trace && time nice -n 15 data.nosync/heur-lab/bin/mtg run --format set:FDN --agents 'phase:hard:play=1:hdraft*8' --rooms 6 --seed 777 --threads 6 --trace --out data.nosync/blue-trace/t1.jsonl 2>&1 | tail -3; ls -la data.nosync/blue-trace
