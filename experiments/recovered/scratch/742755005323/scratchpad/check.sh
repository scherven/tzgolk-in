#!/bin/bash
# type-check the mtg-play binary (debug-free check in the iter profile's own dir)
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg
nice cargo build --profile iter --bin mtg-play -j 4 > /private/tmp/claude-501/s/742755005323/scratchpad/build7.log 2>&1
grep -E "^(error|warning: unused|warning: `mtg)" -A14 /private/tmp/claude-501/s/742755005323/scratchpad/build7.log | head -120
tail -3 /private/tmp/claude-501/s/742755005323/scratchpad/build7.log
