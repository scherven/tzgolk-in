# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T04:08:11.087Z UTC).
# 30 more traced all-phase rooms.
nice -n 15 data.nosync/heur-lab/bin/mtg run --format set:FDN --agents 'phase:hard:play=1:hdraft*8' --rooms 30 --seed 778 --threads 8 --trace --out data.nosync/blue-trace/t2.jsonl 2>&1 | tail -1; ls -la data.nosync/blue-trace; df -h ~ | tail -1
