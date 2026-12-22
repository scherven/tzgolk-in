#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2302a516aea81354.jsonl
# line 260, 2026-09-09T00:56:37.722Z (UTC); written by heredoc to st.sh
# (scratchpad file, never committed; shell variables in job lists were expanded at write time, unexpanded here)
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cd $S/mc; date +%H:%M
for f in w9-champ-vs-greedy w9-oldchamp-vs-greedy w9-8192cp002 w9-8192pmin2 w9-32768cp002 w9-32768pmin2; do
  n=$(grep -c '^{' runs/$f.jsonl 2>/dev/null); printf "%-24s %4s\n" $f "${n:-0}"; done
echo "live: $(pgrep -c -f -- '--out runs/w9') arenas   avail: $(vm_stat | awk '/Pages (free|inactive|speculative|purgeable)/{gsub(/\./,"",$NF); s+=$NF} END{printf "%d", s*16384/1048576}')MB"
