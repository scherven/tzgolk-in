# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T04:32:35.963Z UTC).
# Smoke test of temp=0 on a probed decision.
nice -n 10 data.nosync/heur-lab/bin/mtg5 probe data.nosync/blue-trace/t2.jsonl --room 6 --seed 8722095049402942868 --at 236 --why hard:temp=0 2>&1 | grep -E "^phase|rank" | cut -c1-140; sysctl -n hw.ncpu; tail -1 data.nosync/timing/ab-heur.log; ls data.nosync/timing
