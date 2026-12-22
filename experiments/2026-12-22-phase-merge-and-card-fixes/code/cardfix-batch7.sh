cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/ori-build && export CARGO_TARGET_DIR=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/target.nosync CARGO_BUILD_JOBS=4;
for c in d3d8a06707 22d9c32836; do git checkout -q --detach $c && git log --oneline -1 | cut -c1-80; nice -n 15 cargo test -j 4 -p phase-ai --test ai_quality umbra -- --test-threads 4 2>&1 | grep -E "^test |panicked|left:|right:|test result"; done;
git checkout -q --detach tzgolk/base && git log --oneline -1 | cut -c1-80; nice -n 15 cargo test -j 4 -p phase-ai --test ai_quality umbra -- --test-threads 4 2>&1 | grep -E "^test |panicked|left:|right:|test result";
echo DONE
