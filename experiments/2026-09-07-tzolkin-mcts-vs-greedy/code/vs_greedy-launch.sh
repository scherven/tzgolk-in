# RECOVERED VERBATIM: the Bash tool call at line 1927 (2026-09-08T03:40:11.207Z UTC) of session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl
# Never committed; ran from a session scratchpad that no longer exists.

SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
mkdir -p $SP/vs_greedy
{
for pair in "mcts:2048|heuristic:full|default" "mcts:2048:heuristic:quality|heuristic:full|quality"; do
  IFS='|' read -r c b tag <<< "$pair"
  echo "############ $c  vs  $b ############"
  timeout 5400 ./target/release/arena --candidate "$c" --baseline "$b" --games 400 --concurrency 3 --quiet --resume \
    --out "$SP/vs_greedy/$tag.jsonl" 2>&1 | grep -E "metric|centred|points vs|margin vs|win rate|candidate mean|STRONGER|WEAKER|NOT DISTING|----|p for centred"
  echo
done
} > $SP/vs_greedy/log.txt 2>&1
echo "=== DONE ==="; cat $SP/vs_greedy/log.txt
