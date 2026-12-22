R=/Users/simonchervenak/Documents/GitHub/tzgolk-in; T=/private/tmp/claude-501/s/619014157578/scratchpad/toy
export CARD_TESTER_DIR=$T/d CARD_TESTER_TREE=$T/tree CARD_TESTER_HOME=$T/repo CARD_TESTER_NIGHT=$T/night PATH=$T/bin:$PATH
CT="python3.12 $R/mtg/tools/card_tester.py"; FX=crates/engine/tests/fixtures/integration_cards/all.json
co(){ git add -A; git commit -qm "$1"; }
cd $T/a; git checkout -q -B a tzgolk/fix-sweep
sed -i '' 's/Cat n/Cat y/' cards.txt; echo 'e::a_cat ok' >> tests/integration_4; sed -i '' '$d' $FX; echo '{"key":"Yak","v":"y"},' >> $FX; co cat; $CT hand a HEAD --cards Cat --tests 4:a_cat
touch src/a_together; co pair-a; $CT hand a HEAD --cards PairA
cd $T/b; B=tzgolk/fix-sweep; git checkout -q -B b $B
sed -i '' '$d' $FX; echo '{"key":"Zed","v":"y"},' >> $FX; co zed; $CT hand b HEAD --cards Zed
git checkout -q -B b2 $B; echo 'p::bad fail' > tests/parser; co bad; $CT hand b HEAD --cards BadParser
git checkout -q -B b3 $B; sed -i '' 's/Elk y/Elk n/' cards.txt; co elk; $CT hand b HEAD --cards LosesElk
git checkout -q -B b4 $B; touch src/BROKEN; co broken; $CT hand b HEAD --cards Broken
git checkout -q -B b5 $B; touch src/b_together; co pair-b; $CT hand b HEAD --cards PairB
git checkout -q -B b6 $B; sed -i '' 's/Cat n/Cat maybe/' cards.txt; co clash; $CT hand b HEAD --cards Clash
$CT hand b HEAD --cards X --tests nope; echo "bad tests arg rc=$?"
cd $R; $CT --job $T/job > $T/job/out 2>&1 & P=$!
for i in $(seq 70); do sleep 2; grep -q idle $T/job/status.json 2>/dev/null && [ -z "$(ls $T/d/inbox)" ] && break; kill -0 $P 2>/dev/null || break; done
touch $T/job/STOP; sleep 7; kill -0 $P 2>/dev/null && echo STILL; cat $T/job/out $T/job/status.json; echo; cat $T/d/tester-log.jsonl; $CT reports a; $CT reports b | head -40; git -C $T/repo log --oneline -8; cat $T/repo/$FX; cat $T/repo/cards.txt; git -C $T/repo status --short
