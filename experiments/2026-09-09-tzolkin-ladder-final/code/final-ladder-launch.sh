# RECOVERED VERBATIM: the Bash tool call at line 3779 (2026-09-09T09:04:08.567Z UTC) of session transcript
# ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl
# Never committed; ran from a session scratchpad that no longer exists.

SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
mkdir -p $SP/final
cargo build --release 2>&1 | grep -cE "^error" | sed 's/^/build errors: /'
cp target/release/arena $SP/final/arena_final
git -C /Users/simonchervenak/Documents/GitHub/tzgolk-in rev-parse HEAD > $SP/final/arena_final.rev
echo "pinned at $(cat $SP/final/arena_final.rev | cut -c1-8)"
cat > $SP/final/run.sh <<'SH'
#!/bin/bash
# The headline, on one binary pinned at HEAD, run serially: two 32k arenas
# cannot coexist (measured -- jetsam kills both), and serialising is the only
# thing that works.
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $SP/final
run () { # name candidate baseline games conc
  echo "=== $1 : $2 vs $3 ($4 games) $(date '+%H:%M') ==="
  ./arena_final --candidate "$2" --baseline "$3" --games "$4" --concurrency "$5" \
    --quiet --resume --out "$SP/final/$1.jsonl" 2>&1 \
    | grep -E "metric|centred|points vs|win rate|candidate mean|STRONGER|WEAKER|NOT DISTING|----|p for centred"
  echo
}
run control     heuristic:full                  heuristic:full 400 6
run champ8192   mcts:8192:heuristic:deeper      heuristic:full 800 6
run champ32768  mcts:32768:heuristic:deeper     heuristic:full 400 2
run champ_vs_old mcts:8192:heuristic:deeper mcts:2048:heuristic:quality 400 6
echo "=== ALL DONE $(date '+%H:%M') ==="
SH
chmod +x $SP/final/run.sh
nohup $SP/final/run.sh > $SP/final/log.txt 2>&1 &
sleep 20; head -6 $SP/final/log.txt
