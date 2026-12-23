kill $SSH_AGENT_PID 2>/dev/null
S=/private/tmp/claude-501/s/891920145250/scratchpad/critic-patches; cd $S/ws/mtg
B=$PWD/target/release/build/mtg-aky/67466bce04bafd43/out/boards-67466bce04bafd43; G=$PWD/target/release/build/mtg-aky/894ddabde8b3d326/out/games-894ddabde8b3d326
export WHICH=1 MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=$PWD/data.nosync/human/fdn-decks.jsonl MTG_DECK_MODEL=$PWD/data.nosync/human/fdn-deck-model.json; cd aky
BOARDS=3000 timeout 90 $B --ignored --nocapture spells_read > $S/which-boards.txt 2>&1
GAMES=1500 timeout 240 $G --ignored --nocapture games_read > $S/which-games.txt 2>&1
