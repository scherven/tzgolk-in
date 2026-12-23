. /private/tmp/claude-501/s/891920145250/scratchpad/w3check/env.sh
build declare || { grep -h -E "^error" -A9 $W/build-declare.txt | cut -c1-200 | head -40; exit; }
BOARDS=1500 $W/declare --include-ignored --nocapture 2>&1 | cut -c1-400 | tail -60
