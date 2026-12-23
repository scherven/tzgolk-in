#!/bin/bash
# mk.sh [PROFILE]: copy dev to eng, add the test functions, build crit
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3; cd $S; P=${1:-release}
mkdir -p eng; rsync -a --delete --exclude .git --exclude target --include "/scenarios/" --include "/scenarios/puzzles/***" --exclude "/scenarios/*" dev/ eng.new/ 
sed "s#^p='.*#p='$S/eng.new/crates/antikythera-core/src/state.rs'#" ../critic-patches/instr.py > instr.py; python3 instr.py || exit 1
rsync -rlc --delete eng.new/ eng/
cd crit; L="python3 /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py ${N:-2}"; if [ $P = release ]; then $L cargo build --release 2>&1 | grep -E "^(error|warning: unused)|Finished|-->" ; else $L cargo build --profile $P 2>&1 | grep -E "^error|Finished|-->"; fi
