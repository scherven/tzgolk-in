# ship.sh TITLE BODY CARDS TESTS: commit all tracked changes in cards-a and hand them over.
set -e
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/cards-a
printf '%s\n' "$1 (untested)" "" "$2" "" "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>" > ../../data.nosync/sweep/msg.txt
git commit -qa -F ../../data.nosync/sweep/msg.txt
git log --oneline -1
git status --short | head
python3.12 ../../tools/card_tester.py hand a HEAD --cards "$3" --tests "$4"
python3.12 ../../tools/card_tester.py reports a
