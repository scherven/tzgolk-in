. /private/tmp/claude-501/s/891920145250/scratchpad/w4check/env.sh
cd $W/tree; git -C $R diff mtg/aky/src/check.rs > $W/check2.patch
python3 - <<'P'
import re
W="/private/tmp/claude-501/s/891920145250/scratchpad/w4check/"
head,*h=re.split(r"(?m)^(?=@@ )",open(W+"check2.patch").read())
m=[x for x in h if "places_free" in x or "crate::encode::Decision" in x]; print(len(m)); open(W+"mine2.patch","w").write(head+"".join(m))
P
git checkout -q -- . ; git fetch -q origin; git merge -q --ff-only origin/main; git apply --recount $W/mine2.patch; git status --short; git log --oneline -1
cp $R/mtg/aky/src/game.rs mtg/aky/src/; cd mtg
cargo test --release --offline -p mtg-aky --no-fail-fast -- --include-ignored --test-threads 1 > $W/full.out 2>&1; grep "^test result\|FAILED\|^error" $W/full.out
target.nosync/release/aky-play check sound --games 200 --seed 1 --threads 1
target.nosync/release/aky-play check sound --games 2000 --seed 7000 --threads 1
cp target.nosync/release/aky-play $W/aky-new
