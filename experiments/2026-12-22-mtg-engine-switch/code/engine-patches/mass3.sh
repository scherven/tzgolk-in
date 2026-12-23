cd /private/tmp/claude-501/s/891920145250/scratchpad/engine2
bin/check-3 decks.jsonl 2000 3 1 deal 2>/dev/null | cut -c1-200 > mass3-fdn.txt
bin/check-3 random 3000 3 2 deal 2>/dev/null | cut -c1-200 > mass3-rnd.txt
