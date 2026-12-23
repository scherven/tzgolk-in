kill $SSH_AGENT_PID 2>/dev/null
B=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync/release/build/mtg-aky/91154fe5fd4cab0b/out/boards-91154fe5fd4cab0b
cp $B ./boards-test; export MTG_FORMAT=set:FDN MTG_HUMAN_DECKS=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/fdn-decks.jsonl
D=$PWD; cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/aky; mkdir -p $D/sp
for k in $(seq 0 1499); do SPELL=$k $D/boards-test --ignored --nocapture spells_read > $D/sp/cur.txt 2>&1; grep -q "other lands tapped" $D/sp/cur.txt && cp $D/sp/cur.txt $D/sp/$k.txt; done; echo done > $D/spells.done
