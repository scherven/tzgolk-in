#!/bin/bash
# aky.sh LOG: the tests of mtg/aky on the landed engine
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
python3 tools/slots.py 2 cargo test --release -p mtg-aky --no-fail-fast -- --test-threads 2 > $1 2>&1; echo "exit $?" >> $1
