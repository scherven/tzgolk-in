cd /private/tmp/claude-501/s/891920145250/scratchpad/engine2
bin/check-6 decks.jsonl 1000 3 1 all 2>/dev/null | cut -c1-200 > mass6-fdn.txt
bin/check-6 random 2000 3 2 all 2>/dev/null | cut -c1-200 > mass6-rnd.txt
