. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
set -x
$A check sound --games 3 --seed 18446744073709551000 --threads 1
$A check sound --games 60 --seed 12345678901234567 --threads 1
$A arena --a net:$N1 --b bot:heuristic --deals 1 --threads 1 --quiet
$A arena --a bot:phase --b bot:heuristic --deals 1 --threads 1 --quiet; echo "exit $?"
$A arena --a net:$N1^3 --b random --deals 1 --threads 1 --quiet; echo "exit $?"
$A arena --a net:$N1^5 --b random --deals 1 --threads 1 --quiet; echo "exit $?"
MTG_FLOOR_OFF=nonsense $A arena --a bot:floor --b random --deals 1 --threads 1 --quiet; echo "exit $?"
MTG_FLOOR_RESPONSES=0 $A check sound --games 20 --seed 1 --threads 1
MTG_MAX_OBJECTS=abc $A check sound --games 2 --seed 1 --threads 1
echo; $A check sound --games 200 --seed 1 --threads 1
