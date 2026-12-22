# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T04:25:14.357Z UTC).
# First probe --why on an Aetherize decision.
nice -n 10 target.nosync/iter/mtg probe data.nosync/blue-trace/t2.jsonl --room 3 --seed 5865626836635734338 --at 402 --why hard 2>&1 | grep -v "^waiting_for" | grep -v "^    \|^}" | head -60
