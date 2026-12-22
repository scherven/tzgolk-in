# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-21T04:26:28.231Z UTC).
# Probe --why on four Aetherize decisions.
for a in "3 2729549232737581858 221" "27 6771592397598779386 242" "13 10525806984610623208 333" "6 8722095049402942868 236"; do set -- $a; echo "######## room $1 at $3"; nice -n 10 target.nosync/iter/mtg probe data.nosync/blue-trace/t2.jsonl --room $1 --seed $2 --at $3 --why hard 2>&1 | grep -E "^decision|^P[01]:|bf P|→|rank|top_policies" | sed 's/\x1b\[[0-9;]*m//g' | cut -c1-260; done
