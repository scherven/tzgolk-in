#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 370, 2026-09-07T23:37:19.458Z (UTC); written by heredoc to $R/compares.sh; version 1 of 1
# (scratchpad file, never committed)
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/runs
cmp2 () {
  [ -f "$R/$1.jsonl" ] && [ -f "$R/$2.jsonl" ] || { printf "%-34s  (missing)\n" "$1 - $2"; return; }
  ./target/release/planlab compare "$R/$1.jsonl" "$R/$2.jsonl" 2>/dev/null \
    | sed "s|.*jsonl - .*jsonl:|$(printf '%-34s' "$1 - $2")|"
}
echo "--- the value head ---"
cmp2 g-refit g-refit-flat
cmp2 g-refit g-half
cmp2 g-refit g-identity
echo "--- the focus term ---"
for F in 0.5 1 2 4 8 16; do cmp2 g-refit-f$F g-refit; done
cmp2 g-refit-reach g-refit
cmp2 g-refit-f4-reach g-refit
echo "--- the prior: direction vs concentration ---"
cmp2 bias-h-k8  blind-h-k8
cmp2 bias-h-k32 blind-h-k32
cmp2 bias-h-k32 shuf-h-k32
cmp2 bias-h-k32 named-h-k32
cmp2 bias-h-k32 place-h-k32
echo "--- naming the temple against the gradient ---"
cmp2 priced-nam4  priced-grad
cmp2 priced-nam4  priced-flat4
cmp2 priced-nam12 priced-grad
cmp2 priced-grad  bias-h-k32
cmp2 oneply-t4    priced-grad
echo "--- the three-way split ---"
cmp2 split-both-k32 sched-refit
cmp2 split-both-k32 bias-h-k32
echo "--- budget ---"
cmp2 s1024-priors s1024-shuf
cmp2 s64-priors   s64-shuf
echo "--- which term carries the schedule ---"
for T in held temple engine board monument starvation; do cmp2 g-refit-only-$T g-identity; done
