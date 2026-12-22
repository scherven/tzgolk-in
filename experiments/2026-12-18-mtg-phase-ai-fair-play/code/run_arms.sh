# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-19T04:47:54.376Z UTC).
# Cheat / fair K=1 / fair K=4 arms, 40 rooms each, seed 4242.
cd /private/tmp/claude-501/s/619014157578/scratchpad/phase && rm -f fairprobe.jsonl && for x in "cheat:phase:hard:play" "fair1:phase:hard:play=1" "fair4:phase:hard:play=4"; do n=${x%%:*}; a=${x#*:}; ./mtg-fair run --format set:FDN --agents "$a*4,heuristic*4" --rooms 40 --seed 4242 --threads 3 --out $n.jsonl 2>&1 | tail -1; done
