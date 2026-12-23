#!/bin/bash
# full.sh LOG: every engine test and the scenario corpus on dev
S=/private/tmp/claude-501/s/891920145250/scratchpad/eng3; cd $S
git -C dev rev-parse HEAD > $1; git -C dev diff --stat | tail -1 >> $1
N=2 ./cg.sh $S/dev test --release --workspace --exclude antikythera-py --no-fail-fast >> $1 2>&1; echo "exit $?" >> $1
