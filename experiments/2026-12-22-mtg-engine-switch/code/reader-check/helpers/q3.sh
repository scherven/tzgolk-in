#!/bin/bash
F=/private/tmp/claude-501/s/891920145250/scratchpad/fin
. $F/../chkW1/env.sh
python3 $F/unitmut.py forced_ignored judged_keeps judged_advice_late blockers_split_in_order
(cd $F/../w2check && python3 mut.py blockers_split_in_order)
echo done
