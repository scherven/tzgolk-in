#!/bin/bash
W=/private/tmp/claude-501/s/891920145250/scratchpad/chkW1; . $W/env.sh; cd $W/tree/mtg
cargo test --release -p mtg-aky --test encoder -- --include-ignored 2>&1 | grep "^test"
