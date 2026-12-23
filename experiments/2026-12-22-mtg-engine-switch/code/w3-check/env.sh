kill $SSH_AGENT_PID 2>/dev/null
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
export MTG_FORMAT=${MTG_FORMAT:-set:FDN} MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json
# builds the tests (retries while somebody else's file doesn't compile) and copies the program, so that it can't change while it runs
build() { # test name
  local i; for i in $(seq 1 20); do
    if cargo test --release -p mtg-aky --test $1 --no-run -vv > $W/build-$1.txt 2>&1; then
      cp "$(sed -nE 's/.*Executable .(.*).$/\1/p' $W/build-$1.txt)" $W/$1; return 0; fi
    if grep -q -- "--> aky/\(tests/$1\|src/layer\)" $W/build-$1.txt; then grep -A12 "^error" $W/build-$1.txt | head -80; return 1; fi
    sleep 30; done; echo "still doesn't build"; tail -30 $W/build-$1.txt; return 1; }
W=/private/tmp/claude-501/s/891920145250/scratchpad/w3check
