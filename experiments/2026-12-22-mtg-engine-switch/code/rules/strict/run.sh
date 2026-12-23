# usage: run.sh "EXTRA" N SEED...
export AKY_PLAY=/private/tmp/claude-501/s/891920145250/scratchpad/r1t1/aky-play PHASE_PLAY=/private/tmp/claude-501/s/891920145250/scratchpad/r1t1/phase
X=$1; NN=$2; shift 2
D=/Users/simonchervenak/Documents/GitHub/tzgolk-in/experiments/2026-12-22-mtg-engine-switch/code/rules
M=/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/engines/notes/merge
for s in $*; do
 python3 -I $D/diff.py run $M/r1t1-seed$s $NN $s --skip $D/skip.txt --threads 2 $X || echo FAILED $s
 /private/tmp/claude-501/s/891920145250/scratchpad/r1t1/aky-play2 $M/r1t1-seed$s/pos.jsonl $M/r1t1-seed$s/lead.jsonl $M/r1t1-seed$s/strict.jsonl 2
done
echo end
