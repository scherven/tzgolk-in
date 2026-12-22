R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; T=/private/tmp/claude-501/s/619014157578/scratchpad/toy
export CARD_TESTER_DIR=$T/d CARD_TESTER_TREE=$T/tree CARD_TESTER_HOME=$T/repo CARD_TESTER_NIGHT=$T/night CARD_TESTER_LOOP_CARDS=5 PATH=$T/bin:$PATH
CT="python3.12 $R/mtg/tools/card_tester.py"
rm -f $T/job/* $T/d/tester.json $T/d/tester-log.jsonl $T/d/reports/* $T/d/inbox/*
cd $T/repo; sed -i '' 's/nota/ok/' tests/integration_4; echo 'mandatory_loop_draws::x loopy' > tests/integration; git add -A; git commit -qm "toy loop test"
cd $T/a; git checkout -q -B a tzgolk/fix-sweep
for i in 1 2 3 4 5; do touch src/fix$i; [ $i = 3 ] && touch src/breaks_loop; git add -A; git commit -qm "fix $i"; $CT hand a HEAD --cards "Card$i" >/dev/null; done
cd $R; $CT --job $T/job > $T/job/out 2>&1 & P=$!
w(){ for i in $(seq 30); do sleep 2; grep -q idle $T/job/status.json && [ -z "$(ls $T/d/inbox)" ] && return; done; echo TIMEOUT; }
w; $CT status; $CT reports a
cd $T/a; git rm -q src/breaks_loop; git commit -qm "loop repair"; $CT hand a HEAD --cards Card3 > /dev/null; sleep 6; cd $R; w; $CT status | sed -n 4p; $CT reports a
touch $T/job/STOP; sleep 6; cat $T/job/out
