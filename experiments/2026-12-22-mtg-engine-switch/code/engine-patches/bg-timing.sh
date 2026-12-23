#!/bin/bash
cd /private/tmp/claude-501/s/891920145250/scratchpad/engine2
./timing.sh "$@"; python3 tmsum.py > timing-last.txt
